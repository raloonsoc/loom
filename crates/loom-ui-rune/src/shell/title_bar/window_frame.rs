#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(target_os = "macos"))]
mod traffic_lights;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
pub(super) use linux::{CONTROLS, LEADING_INSET, OWN_FRAME, window_controls};
#[cfg(target_os = "macos")]
pub(super) use macos::{CONTROLS, LEADING_INSET, OWN_FRAME, window_controls};
#[cfg(target_os = "windows")]
pub(super) use windows::{CONTROLS, LEADING_INSET, OWN_FRAME, window_controls};
