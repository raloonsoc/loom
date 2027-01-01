use super::color::Rgba;

const SIXTHS: f32 = 6.0;
const DEGREES_IN_A_SIXTH: f32 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Hsl {
    pub(super) hue: f32,
    pub(super) saturation: f32,
    pub(super) lightness: f32,
}

impl Hsl {
    pub(super) fn degrees(&self) -> f32 {
        self.hue * DEGREES_IN_A_SIXTH
    }
}

impl From<Rgba> for Hsl {
    fn from(color: Rgba) -> Self {
        let most = color.r.max(color.g).max(color.b);
        let spread = most - color.r.min(color.g).min(color.b);
        let lightness = most - spread / 2.0;
        if spread <= f32::EPSILON {
            return Self {
                hue: 0.0,
                saturation: 0.0,
                lightness,
            };
        }
        let hue = if color.r >= most {
            ((color.g - color.b) / spread).rem_euclid(SIXTHS)
        } else if color.g >= most {
            (color.b - color.r) / spread + 2.0
        } else {
            (color.r - color.g) / spread + 4.0
        };
        Self {
            hue,
            saturation: spread / (1.0 - (2.0 * lightness - 1.0).abs()),
            lightness,
        }
    }
}

impl From<Hsl> for Rgba {
    fn from(color: Hsl) -> Self {
        let spread = color.saturation * (1.0 - (2.0 * color.lightness - 1.0).abs());
        let channel = |shift: f32| {
            let away = ((color.hue + shift).rem_euclid(SIXTHS) - 3.0).abs() - 1.0;
            (color.lightness + spread * (away.clamp(0.0, 1.0) - 0.5)).clamp(0.0, 1.0)
        };
        Self {
            r: channel(0.0),
            g: channel(4.0),
            b: channel(2.0),
            a: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::Hue;

    use super::*;
    use crate::theme::accent::hue_color;

    #[test]
    fn every_color_survives_the_trip_through_its_hue() {
        for hue in Hue::ALL {
            let color = hue_color(hue);
            let back = Rgba::from(Hsl::from(color));
            for (one, other) in [(color.r, back.r), (color.g, back.g), (color.b, back.b)] {
                assert!((one - other).abs() < 0.001, "{color:?} {back:?}");
            }
        }
    }

    #[test]
    fn a_grey_has_no_saturation() {
        let grey = Rgba {
            r: 0.5,
            g: 0.5,
            b: 0.5,
            a: 1.0,
        };
        assert!(Hsl::from(grey).saturation.abs() < f32::EPSILON);
    }
}
