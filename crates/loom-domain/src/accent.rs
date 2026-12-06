use std::fmt;
use std::str::FromStr;

use thiserror::Error;

use crate::settings::UnknownSetting;

const HEX_PREFIX: char = '#';
const HEX_DIGITS: usize = 6;
const HEX_RADIX: u32 = 16;
const THEME_NAME: &str = "theme";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hue {
    Blue,
    Purple,
    Pink,
    Red,
    Orange,
    Yellow,
    Green,
    Teal,
}

impl Hue {
    pub const ALL: [Self; 8] = [
        Self::Blue,
        Self::Purple,
        Self::Pink,
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Teal,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Pink => "pink",
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Teal => "teal",
        }
    }
}

impl fmt::Display for Hue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

impl FromStr for Hue {
    type Err = UnknownSetting;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|hue| hue.name() == text)
            .ok_or_else(|| UnknownSetting::new(text))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0:?} is not a #rrggbb color")]
pub struct InvalidHexColor(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HexColor(u32);

impl HexColor {
    #[must_use]
    pub const fn rgb(self) -> u32 {
        self.0
    }
}

impl fmt::Display for HexColor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{HEX_PREFIX}{:06x}", self.0)
    }
}

impl FromStr for HexColor {
    type Err = InvalidHexColor;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || InvalidHexColor(text.to_owned());
        let digits = text.strip_prefix(HEX_PREFIX).ok_or_else(invalid)?;
        if digits.len() != HEX_DIGITS || !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
            return Err(invalid());
        }
        u32::from_str_radix(digits, HEX_RADIX)
            .map(Self)
            .map_err(|_| invalid())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AccentColor {
    #[default]
    Theme,
    Swatch(Hue),
    Custom(HexColor),
}

impl fmt::Display for AccentColor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Theme => formatter.write_str(THEME_NAME),
            Self::Swatch(hue) => hue.fmt(formatter),
            Self::Custom(color) => color.fmt(formatter),
        }
    }
}

impl FromStr for AccentColor {
    type Err = UnknownSetting;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text == THEME_NAME {
            return Ok(Self::Theme);
        }
        if let Ok(hue) = text.parse() {
            return Ok(Self::Swatch(hue));
        }
        text.parse()
            .map(Self::Custom)
            .map_err(|_| UnknownSetting::new(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PINKISH: u32 = 0x00ff_00aa;

    #[test]
    fn every_accent_round_trips_through_its_stored_name() {
        let accents = [AccentColor::Theme, AccentColor::Custom(HexColor(PINKISH))]
            .into_iter()
            .chain(Hue::ALL.map(AccentColor::Swatch));

        for accent in accents {
            assert_eq!(accent.to_string().parse::<AccentColor>(), Ok(accent));
        }
    }

    #[test]
    fn a_custom_accent_is_stored_as_lowercase_hex() {
        assert_eq!(
            AccentColor::Custom(HexColor(PINKISH)).to_string(),
            "#ff00aa"
        );
        assert_eq!("#FF00AA".parse(), Ok(HexColor(PINKISH)));
    }

    #[test]
    fn rejects_text_that_is_not_a_six_digit_hex_color() {
        for text in ["#12345", "ff00aa", "#gg0000", "#ff00aa0", "#+f00aa", ""] {
            assert!(text.parse::<HexColor>().is_err(), "{text:?}");
        }
        assert!("sepia".parse::<AccentColor>().is_err());
    }
}
