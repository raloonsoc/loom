use super::active::{ActiveTheme, Appearance};
use super::color::{Rgba, TRANSPARENT};
use super::contrast::{BLACK, WHITE, contrast, mix};

const READABLE: f32 = 4.55;
const SHADED_ALPHA: f32 = 0.55;
const DARK_SHARE: f32 = 0.35;
const LIGHT_SHARE: f32 = 0.5;
const ALPHA_STEPS: u8 = 100;
const OPAQUE: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Beneath {
    ShadedPicture,
    Anything,
}

impl ActiveTheme {
    pub(crate) fn chrome_glass(&self, beneath: Beneath) -> Rgba {
        let palette = &self.palette;
        if palette.contrast.is_increased() {
            return palette.glass_top;
        }
        let tint = if palette.page_surface == TRANSPARENT {
            tint(palette.page_background, self.appearance)
        } else {
            palette.glass_bottom
        };
        let alpha = match beneath {
            Beneath::ShadedPicture => SHADED_ALPHA,
            Beneath::Anything => self.least_alpha(tint),
        };
        Rgba { a: alpha, ..tint }
    }

    fn least_alpha(&self, tint: Rgba) -> f32 {
        let hardest = match self.appearance {
            Appearance::Dark => WHITE,
            Appearance::Light => BLACK,
        };
        let inks = [self.palette.text, self.palette.muted_text];
        (0..=ALPHA_STEPS)
            .map(|step| f32::from(step) / f32::from(ALPHA_STEPS))
            .filter(|&alpha| alpha >= SHADED_ALPHA)
            .find(|&alpha| {
                let shown = mix(hardest, tint, alpha);
                inks.iter().all(|&ink| contrast(ink, shown) >= READABLE)
            })
            .unwrap_or(OPAQUE)
    }
}

fn tint(ground: Rgba, appearance: Appearance) -> Rgba {
    match appearance {
        Appearance::Dark => mix(ground, BLACK, DARK_SHARE),
        Appearance::Light => mix(ground, WHITE, LIGHT_SHARE),
    }
}

pub(crate) const fn solid(color: Rgba) -> Rgba {
    Rgba { a: OPAQUE, ..color }
}

#[cfg(test)]
mod tests {
    use loom_domain::{AccentColor, WindowMaterial};

    use super::*;
    use crate::theme::palette::hex;
    use crate::theme::{ContrastLevel, Tint};

    const SMALL_TEXT: f32 = 4.5;
    const MENU_ALPHA: f32 = 0.86;
    const TONES: [u32; 6] = [
        0xffff_ffff,
        0x0000_00ff,
        0xff00_00ff,
        0xffe6_00ff,
        0x0020_ffff,
        0x7a5c_4aff,
    ];
    const APPEARANCES: [Appearance; 2] = [Appearance::Light, Appearance::Dark];

    fn plain(appearance: Appearance, contrast: ContrastLevel) -> ActiveTheme {
        ActiveTheme::new(
            appearance,
            WindowMaterial::Opaque,
            AccentColor::Theme,
            contrast,
        )
    }

    fn themes() -> impl Iterator<Item = ActiveTheme> {
        APPEARANCES.into_iter().flat_map(|appearance| {
            let plain = plain(appearance, ContrastLevel::Standard);
            std::iter::once(plain).chain(TONES.into_iter().flat_map(move |tone| {
                [Tint::Even, Tint::Glowing].map(|tint| plain.tinted(&[hex(tone)], tint))
            }))
        })
    }

    #[test]
    fn small_text_reads_on_the_player_with_any_color_behind_it() {
        for theme in themes() {
            let glass = theme.chrome_glass(Beneath::Anything);
            for behind in TONES.map(hex) {
                let shown = mix(behind, solid(glass), glass.a);
                for ink in [theme.palette.text, theme.palette.muted_text] {
                    let reached = contrast(ink, shown);
                    assert!(reached >= SMALL_TEXT, "{glass:?} {behind:?}: {reached}");
                }
            }
        }
    }

    #[test]
    fn the_player_lets_more_through_than_the_menus_once_the_window_has_color() {
        for theme in themes().filter(|theme| theme.palette.page_surface == TRANSPARENT) {
            let glass = theme.chrome_glass(Beneath::Anything);
            assert!(glass.a < MENU_ALPHA, "{:?} {glass:?}", theme.appearance);
        }
    }

    #[test]
    fn small_text_reads_on_the_sidebar_over_the_page() {
        for theme in themes() {
            let glass = theme.chrome_glass(Beneath::ShadedPicture);
            let shown = mix(solid(theme.palette.page_ground()), solid(glass), glass.a);
            for ink in [theme.palette.text, theme.palette.muted_text] {
                let reached = contrast(ink, shown);
                assert!(reached >= SMALL_TEXT, "{glass:?}: {reached}");
            }
        }
    }

    #[test]
    fn increased_contrast_has_solid_glass() {
        for appearance in APPEARANCES {
            let theme = plain(appearance, ContrastLevel::Increased);
            for beneath in [Beneath::ShadedPicture, Beneath::Anything] {
                assert!(theme.chrome_glass(beneath).a >= OPAQUE);
            }
        }
    }
}
