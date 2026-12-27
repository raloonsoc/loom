use thiserror::Error;

use crate::audio_codec::AudioCodec;
use crate::stream_quality::Bitrate;

const HERTZ_PER_KILOHERTZ: u32 = 1_000;

const DOLBY_DIGITAL_SUFFIXES: [&str; 3] = ["ac3", "eac3", "ec3"];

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct DecodedFormat {
    pub codec: Option<AudioCodec>,
    pub sample_rate: Option<Hertz>,
    pub bit_depth: Option<BitDepth>,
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
}
