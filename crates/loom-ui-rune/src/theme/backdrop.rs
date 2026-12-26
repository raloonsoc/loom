use super::color::Rgba;
use super::contrast::{contrast, mix};
use super::palette::Palette;

const READABLE: f32 = 4.5;
const CHROME_OVER_BACKDROP: f32 = 0.3;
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
        a: color.a * (1.0 - level * (1.0 - CHROME_OVER_BACKDROP)),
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
    use crate::theme::gpui_const_value;
    use crate::theme::hue_color;
    use crate::theme::palette::{DARK, LIGHT, hex};

    const WHITE: u32 = 0xffff_ffff;
    const BLACK: u32 = 0x0000_00ff;
    const GPUI_SOURCE: &str = include_str!("../../../loom-ui/src/theme/backdrop.rs");

    fn samples() -> impl Iterator<Item = Rgba> {
        Hue::ALL
            .into_iter()
            .map(hue_color)
            .chain([hex(WHITE), hex(BLACK)])
    }

    #[test]
    fn backdrop_constants_match_gpui() -> Result<(), Box<dyn std::error::Error>> {
        for (declaration, ours) in [
            ("const READABLE: f32 = ", READABLE),
            ("const CHROME_OVER_BACKDROP: f32 = ", CHROME_OVER_BACKDROP),
            ("const FAINT_VEIL: f32 = ", FAINT_VEIL),
            ("const STRONG_VEIL: f32 = ", STRONG_VEIL),
        ] {
            let theirs = gpui_const_value(GPUI_SOURCE, declaration)
                .ok_or_else(|| format!("{declaration} is missing from backdrop.rs"))?
                .parse::<f32>()?;
            assert!(
                (ours - theirs).abs() < f32::EPSILON,
                "{declaration} differs"
            );
        }
        let steps = gpui_const_value(GPUI_SOURCE, "const FADE_STEPS: u8 = ")
            .ok_or("FADE_STEPS is missing from backdrop.rs")?
            .parse::<u8>()?;
        assert_eq!(FADE_STEPS, steps);
        Ok(())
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
    fn chrome_over_the_backdrop_lets_it_show_through() {
        let sidebar = over_backdrop(DARK.sidebar_background, 1.0);

        assert!(sidebar.a < DARK.sidebar_background.a);
        assert_eq!(
            (sidebar.r, sidebar.g, sidebar.b),
            (
                DARK.sidebar_background.r,
                DARK.sidebar_background.g,
                DARK.sidebar_background.b
            )
        );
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
                let panel = composite(over_backdrop(palette.sheet_panel, 1.0), tone);

                for background in [tone, panel] {
                    let faint = composite(veil(&palette, Veil::Faint), background);
                    let strong = composite(veil(&palette, Veil::Strong), background);
                    let muted = contrast(palette.muted_text, faint);

                    assert!(muted >= READABLE, "{color:?} gives {muted}");
                    assert!(contrast(palette.text, strong) >= READABLE, "{color:?}");
                }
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
