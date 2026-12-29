use rune::Color;

use super::contrast::{encoded, linear};

pub(crate) const TRANSPARENT: Rgba = Rgba {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.0,
};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl From<Rgba> for Color {
    fn from(color: Rgba) -> Self {
        Self {
            r: linear(color.r),
            g: linear(color.g),
            b: linear(color.b),
            a: color.a,
        }
    }
}

impl From<Color> for Rgba {
    fn from(color: Color) -> Self {
        Self {
            r: encoded(color.r),
            g: encoded(color.g),
            b: encoded(color.b),
            a: color.a,
        }
    }
}

#[cfg(test)]
mod tests {
    use rune::Color;

    use super::*;

    const FRACTIONAL: Rgba = Rgba {
        r: 0.5,
        g: 0.25,
        b: 0.75,
        a: 0.4,
    };
    const TOLERANCE: f32 = 1e-4;

    #[test]
    fn opaque_extremes_convert_to_white_and_black() {
        let white: Color = Rgba {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        }
        .into();
        let black: Color = Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        }
        .into();

        assert_eq!(white, Color::WHITE);
        assert_eq!(black, Color::BLACK);
    }

    #[test]
    fn fractional_channels_are_not_quantised_to_eight_bits() {
        let converted: Color = FRACTIONAL.into();
        let quantised = Color::srgba(0x8040_bf66);

        for (actual, quantised, name) in [
            (converted.r, quantised.r, "r"),
            (converted.g, quantised.g, "g"),
            (converted.b, quantised.b, "b"),
        ] {
            assert!(
                (actual - quantised).abs() > TOLERANCE,
                "{name} was quantised to eight bits"
            );
        }
        assert!((converted.a - FRACTIONAL.a).abs() < f32::EPSILON);
    }
}
