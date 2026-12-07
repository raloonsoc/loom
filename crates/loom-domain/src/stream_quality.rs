use std::fmt;
use std::str::FromStr;

use thiserror::Error;

use crate::audio_codec::AudioCodec;
use crate::settings::UnknownSetting;

const ORIGINAL_NAME: &str = "original";
const CAP_SEPARATOR: char = '-';

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamFormat {
    Mp3,
    Opus,
}

impl StreamFormat {
    pub const ALL: [Self; 2] = [Self::Mp3, Self::Opus];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::Opus => "opus",
        }
    }

    #[must_use]
    pub const fn codec(self) -> AudioCodec {
        match self {
            Self::Mp3 => AudioCodec::Mp3,
            Self::Opus => AudioCodec::Opus,
        }
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

impl FromStr for StreamFormat {
    type Err = UnknownSetting;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|format| format.name() == text)
            .ok_or_else(|| UnknownSetting::new(text))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a bitrate cap must be above 0 kbps")]
pub struct InvalidBitrate;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Bitrate(u32);

impl Bitrate {
    pub const KBPS_64: Self = Self(64);
    pub const KBPS_96: Self = Self(96);
    pub const KBPS_128: Self = Self(128);
    pub const KBPS_192: Self = Self(192);
    pub const KBPS_256: Self = Self(256);
    pub const KBPS_320: Self = Self(320);

    #[must_use]
    pub const fn kbps(self) -> u32 {
        self.0
    }
}

impl TryFrom<u32> for Bitrate {
    type Error = InvalidBitrate;

    fn try_from(kbps: u32) -> Result<Self, Self::Error> {
        if kbps == 0 {
            return Err(InvalidBitrate);
        }
        Ok(Self(kbps))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum StreamQuality {
    #[default]
    Original,
    Capped {
        bitrate: Bitrate,
        format: StreamFormat,
    },
}

impl StreamQuality {
    #[must_use]
    pub const fn bitrate(self) -> Option<Bitrate> {
        match self {
            Self::Original => None,
            Self::Capped { bitrate, .. } => Some(bitrate),
        }
    }

    #[must_use]
    pub const fn format(self) -> Option<StreamFormat> {
        match self {
            Self::Original => None,
            Self::Capped { format, .. } => Some(format),
        }
    }
}

impl fmt::Display for StreamQuality {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Original => formatter.write_str(ORIGINAL_NAME),
            Self::Capped { bitrate, format } => {
                write!(formatter, "{format}{CAP_SEPARATOR}{}", bitrate.kbps())
            }
        }
    }
}

impl FromStr for StreamQuality {
    type Err = UnknownSetting;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text == ORIGINAL_NAME {
            return Ok(Self::Original);
        }
        let unknown = || UnknownSetting::new(text);
        let (format, kbps) = text.split_once(CAP_SEPARATOR).ok_or_else(unknown)?;
        let bitrate = kbps
            .parse::<u32>()
            .ok()
            .and_then(|kbps| Bitrate::try_from(kbps).ok())
            .ok_or_else(unknown)?;
        Ok(Self::Capped {
            bitrate,
            format: format.parse().map_err(|_| unknown())?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_the_original_quality() {
        assert_eq!(StreamQuality::default(), StreamQuality::Original);
        assert_eq!(StreamQuality::Original.bitrate(), None);
    }

    #[test]
    fn every_quality_round_trips_through_its_stored_name() {
        let qualities = [
            StreamQuality::Original,
            StreamQuality::Capped {
                bitrate: Bitrate::KBPS_128,
                format: StreamFormat::Mp3,
            },
            StreamQuality::Capped {
                bitrate: Bitrate::KBPS_96,
                format: StreamFormat::Opus,
            },
        ];

        for quality in qualities {
            assert_eq!(quality.to_string().parse::<StreamQuality>(), Ok(quality));
        }
    }

    #[test]
    fn stores_a_cap_as_its_format_and_kilobits() {
        let quality = StreamQuality::Capped {
            bitrate: Bitrate::KBPS_320,
            format: StreamFormat::Opus,
        };

        assert_eq!(quality.to_string(), "opus-320");
    }

    #[test]
    fn rejects_a_zero_or_malformed_cap() {
        for text in ["mp3-0", "mp3", "flac-128", "mp3-fast", ""] {
            assert_eq!(
                text.parse::<StreamQuality>(),
                Err(UnknownSetting::new(text)),
                "{text}"
            );
        }
    }

    #[test]
    fn rejects_a_zero_bitrate() {
        assert_eq!(Bitrate::try_from(0), Err(InvalidBitrate));
        assert_eq!(Bitrate::try_from(128), Ok(Bitrate::KBPS_128));
    }
}
