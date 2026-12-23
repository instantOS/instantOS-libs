//! Supervised terminal lifetime for launchers that run inside a subreaper tree.
//!
//! Steam's launch wrapper and reaper wait for all descendants, so a helper
//! process that detaches from a terminal (for example a container pause
//! process started during Konsole startup) keeps the shortcut alive after the
//! terminal window has closed. The supervisor becomes the nearest subreaper
//! before spawning the terminal, adopts those helpers itself, and terminates
//! them once the terminal exits.

use std::io;
use std::process::ExitStatus;

use super::Launcher;

pub(super) fn status(launcher: &Launcher) -> io::Result<ExitStatus> {
    #[cfg(target_os = "linux")]
    {
        linux::status(launcher)
    }
    #[cfg(not(target_os = "linux"))]
    {
        launcher.status()
    }
}

pub(super) fn exit_code(status: ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
        .unwrap_or(1)
}

#[cfg(target_os = "linux")]
mod linux {
    use std::fs;
    use std::io;
    use std::os::raw::{c_int, c_ulong};
    use std::path::Path;
    use std::process::{Child, ExitStatus};
    use std::thread;
    use std::time::{Duration, Instant};

    use super::Launcher;

    const PR_SET_CHILD_SUBREAPER: c_int = 36;
    const PR_GET_CHILD_SUBREAPER: c_int = 37;
    const WNOHANG: c_int = 1;
    const EINTR: c_int = 4;
    const ECHILD: c_int = 10;
    const SIGTERM: c_int = 15;
    const SIGKILL: c_int = 9;
    const TERM_GRACE: Duration = Duration::from_millis(200);
    const KILL_TIMEOUT: Duration = Duration::from_secs(2);
    const POLL_INTERVAL: Duration = Duration::from_millis(10);

    unsafe extern "C" {
        fn prctl(option: c_int, ...) -> c_int;
        fn waitpid(pid: c_int, status: *mut c_int, options: c_int) -> c_int;
        fn kill(pid: c_int, signal: c_int) -> c_int;
    }

    struct Subreaper {
        previous: c_int,
    }

    impl Subreaper {
        fn enter() -> io::Result<Self> {
            let mut previous: c_int = 0;
            if unsafe { prctl(PR_GET_CHILD_SUBREAPER, &mut previous as *mut c_int) } != 0 {
                return Err(io::Error::last_os_error());
            }
            if previous == 0 && unsafe { prctl(PR_SET_CHILD_SUBREAPER, 1 as c_ulong) } != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self { previous })
        }
    }

    impl Drop for Subreaper {
        fn drop(&mut self) {
            unsafe {
                prctl(PR_SET_CHILD_SUBREAPER, self.previous as c_ulong);
            }
        }
    }

    pub(super) fn status(launcher: &Launcher) -> io::Result<ExitStatus> {
        let _subreaper = Subreaper::enter()?;
        let mut child = spawn(launcher)?;
        let status = child.wait()?;
        terminate_leftovers()?;
        Ok(status)
    }

    fn spawn(launcher: &Launcher) -> io::Result<Child> {
        let (child, ()) = launcher.attempt::<Child, ()>(|_| {}, |command| command.spawn())?;
        Ok(child)
    }

    /// Reap already-dead adopted children and report whether live ones remain.
    fn children_alive() -> io::Result<bool> {
        loop {
            let mut status = 0;
            let result = unsafe { waitpid(-1, &mut status, WNOHANG) };
            if result > 0 {
                continue;
            }
            if result == 0 {
                return Ok(true);
            }
            let error = io::Error::last_os_error();
            match error.raw_os_error() {
                Some(EINTR) => continue,
                Some(ECHILD) => return Ok(false),
                _ => return Err(error),
            }
        }
    }

    fn terminate_leftovers() -> io::Result<()> {
        if !children_alive()? {
            return Ok(());
        }
        if !signal_direct_children(SIGTERM) {
            return Ok(());
        }
        let term_deadline = Instant::now() + TERM_GRACE;
        while Instant::now() < term_deadline {
            if !children_alive()? {
                return Ok(());
            }
            thread::sleep(POLL_INTERVAL);
        }

        let kill_deadline = Instant::now() + KILL_TIMEOUT;
        loop {
            if !children_alive()? {
                return Ok(());
            }
            if !signal_direct_children(SIGKILL) {
                return Ok(());
            }
            if Instant::now() >= kill_deadline {
                let _ = children_alive();
                return Ok(());
            }
            thread::sleep(POLL_INTERVAL);
        }
    }

    fn signal_direct_children(signal: c_int) -> bool {
        let children = direct_children();
        if children.is_empty() {
            return false;
        }
        for pid in children {
            unsafe {
                kill(pid, signal);
            }
        }
        true
    }

    fn direct_children() -> Vec<c_int> {
        let mut children = read_proc_children().unwrap_or_default();
        if children.is_empty() {
            children = scan_proc_children();
        }
        children
    }

    fn read_proc_children() -> Option<Vec<c_int>> {
        let path = format!("/proc/self/task/{}/children", std::process::id());
        let text = fs::read_to_string(path).ok()?;
        Some(
            text.split_whitespace()
                .filter_map(|field| field.parse::<c_int>().ok())
                .filter(|pid| *pid > 0)
                .collect(),
        )
    }

    fn scan_proc_children() -> Vec<c_int> {
        let Ok(entries) = fs::read_dir("/proc") else {
            return Vec::new();
        };
        let self_pid = std::process::id() as c_int;
        let mut children = Vec::new();
        for entry in entries.flatten() {
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let Ok(pid) = name.parse::<c_int>() else {
                continue;
            };
            if pid <= 0 || pid == self_pid {
                continue;
            }
            let Ok(stat) = fs::read_to_string(Path::new("/proc").join(&name).join("stat")) else {
                continue;
            };
            let Some(close) = stat.rfind(')') else {
                continue;
            };
            let mut fields = stat[close + 1..].split_whitespace();
            let _state = fields.next();
            let Some(ppid) = fields.next().and_then(|field| field.parse::<c_int>().ok()) else {
                continue;
            };
            if ppid == self_pid {
                children.push(pid);
            }
        }
        children
    }
}
