use super::color::Rgba;
use super::contrast::{contrast, mix};
use super::palette::Palette;

const READABLE: f32 = 4.5;
const FAINT_VEIL: f32 = 0.08;
const STRONG_VEIL: f32 = 0.16;
const FADE_STEPS: u8 = 20;
const FADE_STEP: f32 = 1.0 / FADE_STEPS as f32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Veil {
    Faint,
    Strong,
}

#[must_use]
pub fn over_backdrop(color: Rgba, level: f32) -> Rgba {
    Rgba {
        a: color.a * (1.0 - level),
        ..color
    }
}

#[must_use]
pub fn veil(palette: &Palette, veil: Veil) -> Rgba {
    Rgba {
        a: match veil {
            Veil::Faint => FAINT_VEIL,
            Veil::Strong => STRONG_VEIL,
        },
        ..palette.text
    }
}

#[must_use]
pub fn backdrop_tone(color: Rgba, palette: &Palette) -> Rgba {
    let surface = Rgba {
        a: color.a,
        ..palette.sheet_surface
    };
    (0..=FADE_STEPS)
        .map(|step| mix(color, surface, f32::from(step) * FADE_STEP))
        .find(|&tone| readable(tone, palette))
        .unwrap_or(surface)
}

impl Palette {
    #[must_use]
    pub fn over_backdrop(self, level: f32) -> Self {
        let faint = veil(&self, Veil::Faint);
        let strong = veil(&self, Veil::Strong);
        Self {
            border: over_backdrop(self.border, level),
            surface: blend(self.surface, faint, level),
            icon_surface: blend(self.icon_surface, faint, level),
            hover_background: blend(self.hover_background, faint, level),
            selected_background: blend(self.selected_background, strong, level),
            ..self
        }
    }
}

fn blend(from: Rgba, to: Rgba, share: f32) -> Rgba {
    if share <= 0.0 {
        return from;
    }
    if share >= 1.0 {
        return to;
    }
    let alpha = from.a + (to.a - from.a) * share;
    let channel = |from_channel: f32, to_channel: f32| {
        let (start, end) = (from_channel * from.a, to_channel * to.a);
        (start + (end - start) * share) / alpha
    };
    Rgba {
        r: channel(from.r, to.r),
        g: channel(from.g, to.g),
        b: channel(from.b, to.b),
        a: alpha,
    }
}

fn composite(layer: Rgba, background: Rgba) -> Rgba {
    mix(background, Rgba { a: 1.0, ..layer }, layer.a)
}

fn readable(tone: Rgba, palette: &Palette) -> bool {
    let faint = composite(veil(palette, Veil::Faint), tone);
    let strong = composite(veil(palette, Veil::Strong), tone);
    [
        (palette.muted_text, tone),
        (palette.muted_text, faint),
        (palette.text, strong),
    ]
    .into_iter()
    .all(|(text, background)| contrast(text, background) >= READABLE)
}

#[cfg(test)]
mod tests {
    use loom_domain::Hue;

    use super::*;
    use crate::theme::hue_color;
    use crate::theme::palette::{DARK, LIGHT, hex};

    const WHITE: u32 = 0xffff_ffff;
    const BLACK: u32 = 0x0000_00ff;

    fn assert_same(actual: Rgba, expected: Rgba) {
        let apart = [
            actual.r - expected.r,
            actual.g - expected.g,
            actual.b - expected.b,
            actual.a - expected.a,
        ];
        assert!(
            apart.into_iter().all(|channel| channel.abs() < 0.001),
            "{actual:?} is not {expected:?}"
        );
    }

    fn samples() -> impl Iterator<Item = Rgba> {
        Hue::ALL
            .into_iter()
            .map(hue_color)
            .chain([hex(WHITE), hex(BLACK)])
    }

    #[test]
    fn backdrop_constants_keep_their_exact_values() {
        assert!((READABLE - 4.5).abs() < f32::EPSILON);
        assert!((FAINT_VEIL - 0.08).abs() < f32::EPSILON);
        assert!((STRONG_VEIL - 0.16).abs() < f32::EPSILON);
        assert_eq!(FADE_STEPS, 20);
    }

    #[test]
    fn text_stays_readable_over_any_cover_colour() {
        for palette in [DARK, LIGHT] {
            for color in samples() {
                let tone = backdrop_tone(color, &palette);

                assert!(contrast(palette.muted_text, tone) >= READABLE, "{color:?}");
                assert!(contrast(palette.text, tone) >= READABLE, "{color:?}");
            }
        }
    }

    #[test]
    fn chrome_disappears_over_the_backdrop() {
        for palette in [DARK, LIGHT] {
            let immersed = palette.over_backdrop(1.0);

            assert!(over_backdrop(palette.sidebar_background, 1.0).a <= f32::EPSILON);
            assert!(immersed.border.a <= f32::EPSILON);
        }
    }

    #[test]
    fn a_resting_palette_keeps_its_colours() {
        for palette in [DARK, LIGHT] {
            assert_eq!(palette.over_backdrop(0.0), palette);
        }
    }

    #[test]
    fn surfaces_become_veils_over_the_backdrop() {
        for palette in [DARK, LIGHT] {
            let immersed = palette.over_backdrop(1.0);

            for faint in [
                immersed.surface,
                immersed.icon_surface,
                immersed.hover_background,
            ] {
                assert_same(faint, veil(&palette, Veil::Faint));
            }
            assert_same(immersed.selected_background, veil(&palette, Veil::Strong));
        }
    }

    #[test]
    fn a_surface_turns_into_a_veil_without_flashing() {
        for palette in [DARK, LIGHT] {
            for color in samples() {
                let tone = backdrop_tone(color, &palette);
                let shown =
                    |level: f32| composite(palette.over_backdrop(level).selected_background, tone);
                let (resting, halfway, immersed) = (shown(0.0), shown(0.5), shown(1.0));

                assert_same(halfway, mix(resting, immersed, 0.5));
            }
        }
    }

    #[test]
    fn chrome_fades_with_the_backdrop_level() {
        let resting = over_backdrop(DARK.sidebar_background, 0.0);
        let halfway = over_backdrop(DARK.sidebar_background, 0.5);
        let immersed = over_backdrop(DARK.sidebar_background, 1.0);

        assert_eq!(resting, DARK.sidebar_background);
        assert!(
            immersed.a < halfway.a && halfway.a < resting.a,
            "{halfway:?}"
        );
    }

    #[test]
    fn text_on_the_veils_stays_readable_over_any_cover_colour() {
        for palette in [DARK, LIGHT] {
            for color in samples() {
                let tone = backdrop_tone(color, &palette);
                let faint = composite(veil(&palette, Veil::Faint), tone);
                let strong = composite(veil(&palette, Veil::Strong), tone);
                let muted = contrast(palette.muted_text, faint);

                assert!(muted >= READABLE, "{color:?} gives {muted}");
                assert!(contrast(palette.text, strong) >= READABLE, "{color:?}");
            }
        }
    }

    #[test]
    fn a_strong_veil_is_more_opaque_than_a_faint_one() {
        assert!(veil(&DARK, Veil::Strong).a > veil(&DARK, Veil::Faint).a);
    }

    #[test]
    fn a_dark_cover_colour_survives_on_the_dark_theme() {
        let deep_blue = hex(0x1030_60ff);

        let tone = backdrop_tone(deep_blue, &DARK);

        assert!(tone.b > tone.r && tone.b > tone.g, "{tone:?}");
    }
}
