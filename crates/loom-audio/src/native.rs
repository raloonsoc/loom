#[cfg(target_os = "macos")]
mod apple;
#[cfg(any(target_os = "macos", test))]
mod bits;
#[cfg(any(target_os = "macos", test))]
mod dolby;
#[cfg(any(target_os = "macos", test))]
mod feed;
#[cfg(any(target_os = "macos", test))]
mod probe;
#[cfg(any(target_os = "macos", test))]
mod sniff;

use std::time::Duration;

use loom_domain::{AuthenticatedUrl, OutputDeviceId, SpatialContainer, Surround};

#[cfg(target_os = "macos")]
pub(crate) use apple::output_route;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LoadId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NativePhase {
    #[default]
    Opening,
    Ready,
    Waiting,
    Ended,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NativeStatus {
    pub load: LoadId,
    pub phase: NativePhase,
    pub position: Duration,
    pub surround: Option<Surround>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NativeRequest {
    pub load: LoadId,
    pub url: AuthenticatedUrl,
    pub container: SpatialContainer,
    pub position: Duration,
    pub amplitude: f32,
    pub device: Option<OutputDeviceId>,
}

pub trait NativePlayer: Send {
    fn load(&mut self, request: NativeRequest);

    fn seek(&mut self, load: LoadId, position: Duration);

    fn set_playing(&mut self, playing: bool);

    fn set_amplitude(&mut self, amplitude: f32);

    fn set_output(&mut self, device: Option<OutputDeviceId>);

    fn stop(&mut self);

    fn status(&mut self) -> NativeStatus;
}

#[cfg(target_os = "macos")]
#[must_use]
pub fn system_player() -> Option<Box<dyn NativePlayer>> {
    Some(Box::new(apple::ApplePlayer::default()))
}

#[cfg(not(target_os = "macos"))]
#[must_use]
pub fn system_player() -> Option<Box<dyn NativePlayer>> {
    None
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn output_route(_uid: Option<&str>) -> loom_domain::RouteEndpoint {
    loom_domain::RouteEndpoint::Other
}
