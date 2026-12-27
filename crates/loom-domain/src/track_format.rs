use thiserror::Error;

use crate::audio_codec::AudioCodec;
use crate::spatial_audio::{SpatialContainer, Surround};
use crate::stream_quality::Bitrate;

const HERTZ_PER_KILOHERTZ: u32 = 1_000;

const DOLBY_DIGITAL_SUFFIXES: [&str; 3] = ["ac3", "eac3", "ec3"];
const STEREO_CHANNELS: u8 = 2;
const SPATIAL_CONTAINERS: [(&str, SpatialContainer); 10] = [
    ("mp4", SpatialContainer::Mp4),
    ("m4a", SpatialContainer::M4a),
    ("eac3", SpatialContainer::Eac3),
    ("ec3", SpatialContainer::Eac3),
    ("ac3", SpatialContainer::Ac3),
    ("flac", SpatialContainer::Flac),
    ("wav", SpatialContainer::Wave),
    ("aif", SpatialContainer::Aiff),
    ("aiff", SpatialContainer::Aiff),
    ("caf", SpatialContainer::Caf),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum InvalidTrackFormat {
    #[error("a sample rate must be above 0 Hz")]
    SampleRate,
    #[error("a bit depth must be above 0 bits")]
    BitDepth,
    #[error("a track must have at least one channel")]
    Channels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hertz(u32);

impl Hertz {
    #[must_use]
    pub const fn value(self) -> u32 {
        self.0
    }

    #[must_use]
    pub const fn whole_kilohertz(self) -> u32 {
        self.0 / HERTZ_PER_KILOHERTZ
    }

    #[must_use]
    pub const fn kilohertz_fraction(self) -> u32 {
        self.0 % HERTZ_PER_KILOHERTZ
    }
}

impl TryFrom<u32> for Hertz {
    type Error = InvalidTrackFormat;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        if value == 0 {
            return Err(InvalidTrackFormat::SampleRate);
        }
        Ok(Self(value))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BitDepth(u8);

impl BitDepth {
    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for BitDepth {
    type Error = InvalidTrackFormat;

    fn try_from(bits: u8) -> Result<Self, Self::Error> {
        if bits == 0 {
            return Err(InvalidTrackFormat::BitDepth);
        }
        Ok(Self(bits))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChannelCount(u8);

impl ChannelCount {
    #[must_use]
    pub const fn count(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for ChannelCount {
    type Error = InvalidTrackFormat;

    fn try_from(count: u8) -> Result<Self, Self::Error> {
        if count == 0 {
            return Err(InvalidTrackFormat::Channels);
        }
        Ok(Self(count))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrackFormat {
    pub suffix: Option<String>,
    pub bit_rate: Option<Bitrate>,
    pub bit_depth: Option<BitDepth>,
    pub sample_rate: Option<Hertz>,
    pub channels: Option<ChannelCount>,
}

impl TrackFormat {
    #[must_use]
    pub fn is_dolby_digital(&self) -> bool {
        self.suffix.as_deref().is_some_and(|suffix| {
            DOLBY_DIGITAL_SUFFIXES
                .iter()
                .any(|dolby| suffix.eq_ignore_ascii_case(dolby))
        })
    }

    #[must_use]
    pub fn spatial_container(&self) -> Option<SpatialContainer> {
        let suffix = self.suffix.as_deref()?;
        let surround = self.is_dolby_digital()
            || self
                .channels
                .is_some_and(|channels| channels.count() > STEREO_CHANNELS);
        SPATIAL_CONTAINERS
            .iter()
            .filter(|_| surround)
            .find(|(known, _)| suffix.eq_ignore_ascii_case(known))
            .map(|(_, container)| *container)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct DecodedFormat {
    pub codec: Option<AudioCodec>,
    pub sample_rate: Option<Hertz>,
    pub bit_depth: Option<BitDepth>,
    pub surround: Option<Surround>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_for_every_unit() {
        assert_eq!(Hertz::try_from(0), Err(InvalidTrackFormat::SampleRate));
        assert_eq!(BitDepth::try_from(0), Err(InvalidTrackFormat::BitDepth));
        assert_eq!(ChannelCount::try_from(0), Err(InvalidTrackFormat::Channels));
    }

    #[test]
    fn splits_a_sample_rate_into_kilohertz() -> Result<(), InvalidTrackFormat> {
        let cd = Hertz::try_from(44_100)?;
        let studio = Hertz::try_from(96_000)?;

        assert_eq!((cd.whole_kilohertz(), cd.kilohertz_fraction()), (44, 100));
        assert_eq!(
            (studio.whole_kilohertz(), studio.kilohertz_fraction()),
            (96, 0)
        );

        Ok(())
    }

    #[test]
    fn a_track_without_format_data_knows_nothing_about_it() {
        let format = TrackFormat::default();

        assert_eq!(format.suffix, None);
        assert_eq!(format.bit_rate, None);
        assert_eq!(format.sample_rate, None);
    }

    #[test]
    fn recognizes_dolby_digital_files_by_their_suffix() {
        let with_suffix = |suffix: &str| TrackFormat {
            suffix: Some(suffix.to_owned()),
            ..TrackFormat::default()
        };

        for suffix in ["ac3", "eac3", "ec3", "EAC3"] {
            assert!(with_suffix(suffix).is_dolby_digital(), "{suffix}");
        }
        for suffix in ["flac", "m4a", "mka"] {
            assert!(!with_suffix(suffix).is_dolby_digital(), "{suffix}");
        }
        assert!(!TrackFormat::default().is_dolby_digital());
    }

    #[test]
    fn surround_and_dolby_files_in_known_containers_suit_the_system_player()
    -> Result<(), InvalidTrackFormat> {
        let file = |suffix: &str, channels: u8| -> Result<TrackFormat, InvalidTrackFormat> {
            Ok(TrackFormat {
                suffix: Some(suffix.to_owned()),
                channels: Some(ChannelCount::try_from(channels)?),
                ..TrackFormat::default()
            })
        };

        for (suffix, channels, container) in [
            ("eac3", 2, SpatialContainer::Eac3),
            ("ac3", 6, SpatialContainer::Ac3),
            ("M4A", 6, SpatialContainer::M4a),
            ("mp4", 8, SpatialContainer::Mp4),
            ("flac", 6, SpatialContainer::Flac),
            ("wav", 6, SpatialContainer::Wave),
        ] {
            assert_eq!(
                file(suffix, channels)?.spatial_container(),
                Some(container),
                "{suffix}"
            );
        }
        for (suffix, channels) in [("flac", 2), ("m4a", 2), ("mka", 6), ("ogg", 6), ("mp3", 6)] {
            assert_eq!(
                file(suffix, channels)?.spatial_container(),
                None,
                "{suffix}"
            );
        }
        let unnumbered = TrackFormat {
            suffix: Some("ec3".to_owned()),
            ..TrackFormat::default()
        };
        assert_eq!(unnumbered.spatial_container(), Some(SpatialContainer::Eac3));
        Ok(())
    }
}
