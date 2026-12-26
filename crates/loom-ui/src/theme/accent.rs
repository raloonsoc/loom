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
    use crate::theme::palette::{DARK, LIGHT};

    const READABLE: f32 = 4.5;

    #[test]
    fn hues_and_highlight_tint_keep_their_exact_values() {
        let expected = [
            (Hue::Blue, 0x408c_ffff),
            (Hue::Purple, 0x9b6b_f2ff),
            (Hue::Pink, 0xe85d_9cff),
            (Hue::Red, 0xe54d_4dff),
            (Hue::Orange, 0xf08a_3cff),
            (Hue::Yellow, 0xe6b8_29ff),
            (Hue::Green, 0x3fb9_6bff),
            (Hue::Teal, 0x26b0_b0ff),
        ];
        for (hue, rgba) in expected {
            assert_eq!(hue_color(hue), hex(rgba), "{hue}");
        }
        assert!((HIGHLIGHT_TINT - 0.2).abs() < f32::EPSILON);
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
