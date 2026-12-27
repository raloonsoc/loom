use crate::id::OutputDeviceId;
use crate::track_format::ChannelCount;

const STEREO_CHANNELS: u16 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SpatialAudio {
    #[default]
    Automatic,
    Always,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RouteEndpoint {
    BuiltInSpeakers,
    BluetoothHeadphones,
    #[default]
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OutputRoute {
    pub endpoint: RouteEndpoint,
    pub channels: u16,
    pub device: Option<OutputDeviceId>,
}

impl OutputRoute {
    #[must_use]
    pub fn renders_surround(&self) -> bool {
        matches!(
            self.endpoint,
            RouteEndpoint::BuiltInSpeakers | RouteEndpoint::BluetoothHeadphones
        ) || self.channels > STEREO_CHANNELS
    }
}

impl SpatialAudio {
    #[must_use]
    pub fn allows(self, route: &OutputRoute) -> bool {
        match self {
            Self::Automatic => route.renders_surround(),
            Self::Always => true,
            Self::Off => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SurroundKind {
    Atmos,
    DolbyDigitalPlus,
    DolbyDigital,
    Multichannel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Surround {
    pub kind: SurroundKind,
    pub channels: Option<ChannelCount>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpatialContainer {
    Mp4,
    M4a,
    Eac3,
    Ac3,
    Flac,
    Wave,
    Aiff,
    Caf,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(endpoint: RouteEndpoint, channels: u16) -> OutputRoute {
        OutputRoute {
            endpoint,
            channels,
            device: None,
        }
    }

    #[test]
    fn automatic_uses_the_system_player_only_where_surround_can_be_heard() {
        let automatic = SpatialAudio::Automatic;

        assert!(automatic.allows(&route(RouteEndpoint::BuiltInSpeakers, 2)));
        assert!(automatic.allows(&route(RouteEndpoint::BluetoothHeadphones, 2)));
        assert!(automatic.allows(&route(RouteEndpoint::Other, 6)));
        assert!(!automatic.allows(&route(RouteEndpoint::Other, 2)));
        assert!(!automatic.allows(&OutputRoute::default()));
    }

    #[test]
    fn always_and_off_ignore_the_output() {
        for route in [
            route(RouteEndpoint::Other, 2),
            route(RouteEndpoint::BuiltInSpeakers, 2),
        ] {
            assert!(SpatialAudio::Always.allows(&route));
            assert!(!SpatialAudio::Off.allows(&route));
        }
    }
}
