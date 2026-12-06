#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(target_os = "macos"))]
mod traffic_lights;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
pub(super) use linux::{LEADING_INSET, drag_region, window_controls};
#[cfg(target_os = "macos")]
pub(super) use macos::{LEADING_INSET, drag_region, window_controls};
#[cfg(all(test, not(target_os = "macos")))]
pub(super) use traffic_lights::WindowButton;
#[cfg(target_os = "windows")]
pub(super) use windows::{LEADING_INSET, drag_region, window_controls};
