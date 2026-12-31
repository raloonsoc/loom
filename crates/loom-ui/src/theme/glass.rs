use super::active::{ActiveTheme, Appearance};
use super::color::{Rgba, TRANSPARENT};
use super::contrast::{BLACK, WHITE, contrast, mix};

const READABLE: f32 = 4.55;
const LEAST_ALPHA: f32 = 0.42;
const SIDEBAR_DARK_SHARE: f32 = 0.2;
const PLAYER_DARK_SHARE: f32 = 0.35;
const LIGHT_SHARE: f32 = 0.5;
const ALPHA_STEPS: u8 = 100;
const OPAQUE: f32 = 1.0;
const NO_SHEEN: [f32; 3] = [0.0; 3];
const SIDEBAR_SHEEN_DARK: [f32; 3] = [0.12, 0.035, 0.06];
const SIDEBAR_SHEEN_LIGHT: [f32; 3] = [0.40, 0.08, 0.22];
const PLAYER_SHEEN_DARK: [f32; 3] = [0.03, 0.01, 0.02];
const PLAYER_SHEEN_LIGHT: [f32; 3] = [0.30, 0.0, 0.16];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Beneath {
    ShadedPicture,
    Anything,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Glass {
    pub(crate) tint: Rgba,
    pub(crate) sheen: [f32; 3],
    appearance: Appearance,
}

impl Glass {
    pub(crate) fn hardest_to_read_on(self) -> Rgba {
        let strengths = self.sheen.into_iter();
        let sheen = match self.appearance {
            Appearance::Dark => strengths.fold(0.0, f32::max),
            Appearance::Light => strengths.fold(OPAQUE, f32::min),
        };
        let alpha = sheen + self.tint.a * (OPAQUE - sheen);
        Rgba {
            a: alpha,
            ..mix(solid(self.tint), WHITE, sheen / alpha.max(f32::EPSILON))
        }
    }

    pub(crate) fn solid(self) -> Self {
        Self {
            tint: solid(self.tint),
            sheen: NO_SHEEN,
            ..self
        }
    }
}

impl ActiveTheme {
    pub(crate) fn chrome_glass(&self, beneath: Beneath) -> Glass {
        let palette = &self.palette;
        let appearance = self.appearance;
        if palette.contrast.is_increased() {
            return Glass {
                tint: palette.glass_top,
                sheen: NO_SHEEN,
                appearance,
            };
        }
        let tint = if palette.page_surface == TRANSPARENT {
            tint(palette.page_background, appearance, beneath)
        } else {
            palette.glass_bottom
        };
        let sheen = match (beneath, appearance) {
            (Beneath::ShadedPicture, Appearance::Dark) => SIDEBAR_SHEEN_DARK,
            (Beneath::ShadedPicture, Appearance::Light) => SIDEBAR_SHEEN_LIGHT,
            (Beneath::Anything, Appearance::Dark) => PLAYER_SHEEN_DARK,
            (Beneath::Anything, Appearance::Light) => PLAYER_SHEEN_LIGHT,
        };
        let glass = |a: f32| Glass {
            tint: Rgba { a, ..tint },
            sheen,
            appearance,
        };
        match beneath {
            Beneath::ShadedPicture => glass(LEAST_ALPHA),
            Beneath::Anything => self.clearest(glass),
        }
    }

    fn clearest(&self, glass: impl Fn(f32) -> Glass) -> Glass {
        let hardest = match self.appearance {
            Appearance::Dark => WHITE,
            Appearance::Light => BLACK,
        };
        let inks = [self.palette.text, self.palette.muted_text];
        (0..=ALPHA_STEPS)
            .map(|step| f32::from(step) / f32::from(ALPHA_STEPS))
            .filter(|&alpha| alpha >= LEAST_ALPHA)
            .map(&glass)
            .find(|glass| {
                let over = glass.hardest_to_read_on();
                let shown = mix(hardest, solid(over), over.a);
                inks.iter().all(|&ink| contrast(ink, shown) >= READABLE)
            })
            .unwrap_or_else(|| glass(OPAQUE))
    }
}

fn tint(ground: Rgba, appearance: Appearance, beneath: Beneath) -> Rgba {
    match (appearance, beneath) {
        (Appearance::Dark, Beneath::ShadedPicture) => mix(ground, BLACK, SIDEBAR_DARK_SHARE),
        (Appearance::Dark, Beneath::Anything) => mix(ground, BLACK, PLAYER_DARK_SHARE),
        (Appearance::Light, _) => mix(ground, WHITE, LIGHT_SHARE),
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
            let glass = theme.chrome_glass(Beneath::Anything).hardest_to_read_on();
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
            let glass = theme.chrome_glass(Beneath::Anything).hardest_to_read_on();
            assert!(glass.a < MENU_ALPHA, "{:?} {glass:?}", theme.appearance);
        }
    }

    #[test]
    fn small_text_reads_on_the_sidebar_over_the_page() {
        for theme in themes() {
            let glass = theme
                .chrome_glass(Beneath::ShadedPicture)
                .hardest_to_read_on();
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
                assert!(theme.chrome_glass(beneath).tint.a >= OPAQUE);
            }
        }
    }
}
