//! Shared IPC value types. Keep compositor state and UI policy in consumers.
use bincode::{Decode, Encode};
use serde::{Deserialize, Serialize};

/// Source used by instantWM's protocol fingerprint, including shared wire types.
#[doc(hidden)]
pub const SCHEMA_SOURCE: &str = include_str!("lib.rs");

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    bincode::Encode,
    bincode::Decode,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct OutputMode {
    pub width: i32,
    pub height: i32,
    pub refresh_millihertz: i32,
}

/// Dimensions accepted by both configuration and IPC, bounded by compositor geometry.
pub fn parse_mode_dimensions(resolution: &str) -> Option<(i32, i32)> {
    let (width, height) = resolution.split_once('x')?;
    let width: i32 = width.parse().ok()?;
    let height: i32 = height.parse().ok()?;
    (width > 0 && height > 0).then_some((width, height))
}

/// Validate and round Hz to the millihertz used by output protocols.
pub fn refresh_hz_to_millihertz(rate: f64) -> Option<i32> {
    let millihertz = (rate * 1000.0).round();
    (rate.is_finite() && millihertz >= 1.0 && millihertz <= f64::from(i32::MAX))
        .then_some(millihertz as i32)
}

impl std::str::FromStr for OutputMode {
    type Err = String;

    /// Parse a mode string like "1920x1080@60.000" into an OutputMode.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let invalid = || format!("invalid monitor mode: {s}");
        let (res, rate_str) = s.split_once('@').ok_or_else(invalid)?;
        let (width, height) = parse_mode_dimensions(res).ok_or_else(invalid)?;
        let rate_hz: f64 = rate_str.parse().map_err(|_| invalid())?;
        let refresh_millihertz = refresh_hz_to_millihertz(rate_hz).ok_or_else(invalid)?;
        Ok(Self {
            width,
            height,
            refresh_millihertz,
        })
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Encode, Decode,
)]
pub enum VrrSupport {
    Unsupported,
    RequiresModeset,
    Supported,
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq, Serialize, Default, Encode, Decode)]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "lowercase")]
pub enum VrrMode {
    #[default]
    Off,
    Auto,
    On,
}

#[derive(Debug, Clone, Decode, Encode, serde::Serialize, serde::Deserialize)]
pub struct MonitorInfo {
    /// Stable identifier, distinct from display ordering.
    pub id: u64,
    /// Current spatial position in the monitor list.
    pub position: usize,
    /// Backend-assigned monitor number retained for diagnostics.
    pub backend_index: i32,
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub x: i32,
    pub y: i32,
    pub is_selected: bool,
    pub vrr_support: VrrSupport,
    pub vrr_mode: Option<VrrMode>,
    pub vrr_enabled: bool,
    /// Other physical outputs presenting this logical monitor: realized
    /// mirrors and clones set up by other tools.
    pub mirrors: Vec<String>,
    /// Mirror declarations targeting this logical monitor, including heads
    /// that are disconnected or whose output configuration has not applied.
    pub requested_mirrors: Vec<String>,
}

/// Modes for a specific display.
#[derive(Debug, Clone, Decode, Encode, serde::Serialize, serde::Deserialize)]
pub struct DisplayModes {
    pub name: String,
    pub modes: Vec<OutputMode>,
}
