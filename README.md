# instantOS-libs

Small shared Rust crates for instantOS projects. Consumers use Git dependencies;
Cargo.lock pins the exact revision. There is no crates.io publishing workflow.

## instantos-terminal

A synchronous, dependency-free Unix terminal launcher shared by instantWM
and instantCLI. It supports kitty, foot/footclient, alacritty,
wezterm, ghostty, gnome-terminal, konsole, xterm and st. Unknown executables and
custom wrappers are treated as accepting `--class`, `--title` and `-e`.
Wezterm has no startup title option, so title requests are omitted for it.
Konsole has no CLI option for a custom window class/app ID, so app ID requests
are omitted for it.

```toml
[dependencies]
instantos-terminal = { git = "https://github.com/instantOS/instantOS-libs" }
```

```rust,no_run
use instantos_terminal::Launcher;

Launcher::new("nvim")
    .arg("notes with spaces.md")
    .app_id("scratchpad_notes")
    .title("Notes")
    .spawn_detached()?;
# Ok::<(), std::io::Error>(())
```

Use `Launcher::default()` for an ordinary terminal window. `spawn_with` lets a
window manager supply activation environment, process-group and stdio policy
for every attempt and returns `(Child, metadata)` for the successful attempt.
`spawn` returns an owned child, which the caller must wait for or arrange to reap.
`status` waits for the terminal; `exec` replaces the caller process.
`status_supervised` and `exec_supervised` add Linux child-subreaper clean-up:
they adopt helper processes detached by the terminal and terminate them after
the terminal exits, so a launcher's outer subreaper sees the session end
instead of waiting for leaked terminal helpers. Other platforms behave like
`status` and `exec` respectively.
`spawn_detached` returns a PID, creates an independent process group with null
stdio, and transfers child ownership to one shared reaper worker. The worker
sleeps when idle; it is not a separate daemon or one thread per terminal.
There is deliberately no `launch` method that silently drops a child handle.

Request fields are private. Use `.working_directory(path)` to choose a directory
without a shell command, along with `.args`, `.app_id`, `.title`, `.fullscreen`
and `.terminal`. Fullscreen maps to the terminal's startup option where one
exists (konsole, foot, xterm, gnome-terminal, kitty) and is omitted otherwise.
`cli_args()` serializes the same request for delegation through
`ins terminal` or another shared CLI entry point. Only the receiving process
selects the terminal; callers do not reconstruct terminal-specific flags.

Selection order:

1. Explicit `.terminal(...)` override, if supplied. This is strict and never
   falls back to a different terminal.
2. `$TERMINAL`, interpreted as one executable name or path, without shell parsing.
3. `$HOME/.config/instantos/default/terminal`, the existing instantOS alias.
4. Fallback candidates compatible with the child environment. Foot is included only when a Wayland
   display or socket is available in the environment passed to the child.

A successful plain launch performs no config read, availability probe or profile
lookup and starts no helper. The kernel resolves the alias during execution.
Requests containing command arguments, app ID or title need the terminal's
argument dialect: absolute/relative executable paths are resolved with
`read_link`, without a preliminary availability check or canonicalization.
Selection is evaluated for each launch; changing the alias takes effect without
restarting the session. Display detection runs once per automatic selection,
only after configured choices fail to execute. It uses the effective child
environment after the spawn callback, including removed or cleared variables.
Successful configured launches do not inspect display variables. Detection only
reads environment variables; it does not probe files, sockets or processes.
There is no public backend enum, backend builder or CLI flag, and no global
session cache.

Only execution errors with `ErrorKind::NotFound` trigger fallback. Permission
errors and child exit statuses are returned directly. A terminal which starts
and crashes does not trigger another launch. Installations with a known-broken
terminal should explicitly select a working one. Fallback never changes the
saved preference.

`ensure_default` fills a missing alias or repairs a dangling link during explicit
setup. It preserves custom files and live symlinks. `set_default` changes a
preference using atomic symlink replacement. Configuration writes never happen
as a side effect of opening a terminal. The alias intentionally retains its
established location independently of XDG_CONFIG_HOME.

## Script interface

```sh
cargo install --git https://github.com/instantOS/instantOS-libs instantos-terminal
instantterminal
instantterminal --app-id scratchpad_notes --title Notes -- nvim notes.md
instantterminal --terminal foot -- sh -c 'printf "hello\n"; read answer'
instantterminal --ensure-default
```

instantCLI exposes the same interface as `ins terminal`, dispatching before
normal CLI/UI/runtime initialization and replacing itself with the terminal.
Scripts can use this installed binary without an additional runtime package.
Application discovery and selection belong to `ins launch`; instantMENU is a
menu renderer and does not launch terminals. Script entry points incur the cost
of loading their executable; native consumers link the crate and launch directly.
Use the standalone `instantterminal` binary when the smallest script entry point
is needed. `-e` is also accepted as a command delimiter for application-launcher
integration. Prefer `--` in new scripts.

## Development

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Add crates only when there is a concrete shared consumer. Keep application UI,
compositor integration and async runtimes out of this library. Breaking API
changes are acceptable: update consumers together and refresh their Git lockfile
entries with `cargo update -p instantos-terminal`.

## instantos-ipc

Shared display IPC contracts for instantWM and instantCLI: `OutputMode`,
`DisplayModes`, `MonitorInfo`, `VrrSupport`, and `VrrMode`. Modes use signed
32-bit dimensions and `refresh_millihertz`, matching compositor geometry and
output protocols. The old `refresh_mhz` field is not accepted. Monitor geometry
is logical desktop geometry; it does not identify an exact physical mode or
active refresh rate.

The crate owns JSON and bincode serialization and mode-string parsing. The
optional `clap` feature adds command-line value parsing for `VrrMode`. Consumers
own UI formatting, backend integration, and checked conversions to other models.
instantWM includes `SCHEMA_SOURCE` in its protocol fingerprint so shared contract
changes invalidate mismatched compositor/control binaries.

During coordinated development both consumers use the sibling checkout at
`../instantOS-libs/crates/instantos-ipc`. Before distributing standalone source
checkouts, publish the library commit and switch these dependencies to Git,
following the `instantos-terminal` dependency convention above.
