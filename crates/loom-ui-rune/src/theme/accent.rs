use loom_domain::{AccentColor, Hue};

use super::color::Rgba;
use super::contrast::readable_on;
use super::palette::{Palette, hex};

const OPAQUE: u32 = 0xff;
const CHANNEL_BITS: u32 = 8;
const HIGHLIGHT_TINT: f32 = 0.2;
const OPAQUE_ALPHA: f32 = 1.0;

fn tint(color: Rgba, base: Rgba, amount: f32) -> Rgba {
    let mix = |accent: f32, under: f32| under + (accent - under) * amount;
    Rgba {
        r: mix(color.r, base.r),
        g: mix(color.g, base.g),
        b: mix(color.b, base.b),
        a: OPAQUE_ALPHA,
    }
}

#[must_use]
pub const fn hue_color(hue: Hue) -> Rgba {
    hex(match hue {
        Hue::Blue => 0x408c_ffff,
        Hue::Purple => 0x9b6b_f2ff,
        Hue::Pink => 0xe85d_9cff,
        Hue::Red => 0xe54d_4dff,
        Hue::Orange => 0xf08a_3cff,
        Hue::Yellow => 0xe6b8_29ff,
        Hue::Green => 0x3fb9_6bff,
        Hue::Teal => 0x26b0_b0ff,
    })
}

#[must_use]
pub const fn accent_color(accent: AccentColor) -> Option<Rgba> {
    match accent {
        AccentColor::Theme => None,
        AccentColor::Swatch(hue) => Some(hue_color(hue)),
        AccentColor::Custom(color) => Some(hex((color.rgb() << CHANNEL_BITS) | OPAQUE)),
    }
}

#[must_use]
pub fn with_accent(palette: &Palette, accent: AccentColor) -> Palette {
    let Some(color) = accent_color(accent) else {
        return *palette;
    };
    Palette {
        accent: color,
        on_accent: readable_on(color),
        switch_on: color,
        playing_accent: color,
        positive_surface: tint(color, palette.surface, HIGHLIGHT_TINT),
        ..*palette
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::HexColor;

    use super::*;
    use crate::theme::contrast::contrast;
    use crate::theme::gpui_const_value;
    use crate::theme::palette::{DARK, LIGHT};

    const READABLE: f32 = 4.5;
    const GPUI_SOURCE: &str = include_str!("../../../loom-ui/src/theme/accent.rs");
    const HUE_COUNT: usize = 8;

    fn hue_entries() -> [(&'static str, Rgba); HUE_COUNT] {
        [
            ("Blue", hue_color(Hue::Blue)),
            ("Purple", hue_color(Hue::Purple)),
            ("Pink", hue_color(Hue::Pink)),
            ("Red", hue_color(Hue::Red)),
            ("Orange", hue_color(Hue::Orange)),
            ("Yellow", hue_color(Hue::Yellow)),
            ("Green", hue_color(Hue::Green)),
            ("Teal", hue_color(Hue::Teal)),
        ]
    }

    fn parse_hues() -> Result<Vec<(String, u32)>, Box<dyn std::error::Error>> {
        let mut hues = Vec::new();
        for line in GPUI_SOURCE.lines() {
            let line = line.trim();
            let Some((left, right)) = line
                .strip_suffix(',')
                .and_then(|line| line.split_once("=>"))
            else {
                continue;
            };
            let Some(variant) = left.trim().strip_prefix("Hue::") else {
                continue;
            };
            let Some(digits) = right.trim().strip_prefix("0x") else {
                continue;
            };
            hues.push((
                variant.to_owned(),
                u32::from_str_radix(&digits.replace('_', ""), 16)?,
            ));
        }
        Ok(hues)
    }

    #[test]
    fn hues_match_the_gpui_palette() -> Result<(), Box<dyn std::error::Error>> {
        let parsed = parse_hues()?;
        let count = parsed.len();
        assert_eq!(count, HUE_COUNT, "accent.rs lists {count} hues");
        for (hue, ours) in hue_entries() {
            let Some((_, raw)) = parsed.iter().find(|(name, _)| name.as_str() == hue) else {
                return Err(format!("accent.rs is missing {hue}").into());
            };
            assert_eq!(ours, hex(*raw), "{hue} differs from the GPUI hue");
        }
        Ok(())
    }

    #[test]
    fn the_highlight_tint_matches_gpui() -> Result<(), Box<dyn std::error::Error>> {
        let tint = gpui_const_value(GPUI_SOURCE, "const HIGHLIGHT_TINT: f32 = ")
            .ok_or("HIGHLIGHT_TINT is missing from accent.rs")?
            .parse::<f32>()?;
        assert!((HIGHLIGHT_TINT - tint).abs() < f32::EPSILON);
        Ok(())
    }

    #[test]
    fn the_theme_accent_leaves_the_palette_as_designed() {
        assert_eq!(with_accent(&DARK, AccentColor::Theme), DARK);
        assert_eq!(with_accent(&LIGHT, AccentColor::Theme), LIGHT);
    }

    #[test]
    fn the_designed_accent_keeps_its_labels_readable() {
        for palette in [LIGHT, DARK] {
            assert!(contrast(palette.on_accent, palette.accent) >= READABLE);
        }
    }

    #[test]
    fn every_swatch_keeps_its_labels_readable() {
        for hue in Hue::ALL {
            let palette = with_accent(&DARK, AccentColor::Swatch(hue));

            assert_eq!(palette.accent, hue_color(hue));
            assert_eq!(palette.switch_on, hue_color(hue));
            assert!(
                contrast(palette.on_accent, palette.accent) >= READABLE,
                "{hue}"
            );
        }
    }

    #[test]
    fn the_playing_highlight_follows_the_accent() {
        let palette = with_accent(&DARK, AccentColor::Swatch(Hue::Blue));
        let highlight = palette.positive_surface;

        assert_ne!(highlight, DARK.positive_surface);
        assert!(
            highlight.b > highlight.g && highlight.b > highlight.r,
            "{highlight:?}"
        );
        assert!(
            highlight.b < hue_color(Hue::Blue).b,
            "the highlight stays subtle"
        );
    }

    #[test]
    fn a_custom_accent_uses_the_typed_color() -> Result<(), Box<dyn std::error::Error>> {
        let palette = with_accent(&LIGHT, AccentColor::Custom("#ff00aa".parse::<HexColor>()?));

        assert_eq!(palette.accent, hex(0xff00_aaff));

        Ok(())
    }
}
