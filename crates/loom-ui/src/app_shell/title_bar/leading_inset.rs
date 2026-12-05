#[cfg(target_os = "macos")]
pub(super) const LEADING_INSET: f32 = 88.0;
#[cfg(not(target_os = "macos"))]
pub(super) const LEADING_INSET: f32 = 20.0;
