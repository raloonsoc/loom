use super::active::{ActiveTheme, Appearance, GlassFinish};
use super::color::{Rgba, TRANSPARENT};
use super::contrast::{BLACK, WHITE, contrast, mix};
use super::palette::Palette;

const READABLE: f32 = 4.55;
const LEAST_ALPHA: f32 = 0.42;
const SIDEBAR_DARK_SHARE: f32 = 0.2;
const PLAYER_DARK_SHARE: f32 = 0.35;
const LIGHT_SHARE: f32 = 0.5;
const ALPHA_STEPS: u8 = 100;
const OPAQUE: f32 = 1.0;
const NO_SHINE: f32 = 0.0;
const SIDEBAR_SHINE_DARK: f32 = 0.09;
const SIDEBAR_SHINE_LIGHT: f32 = 0.35;
const SIDEBAR_FROST_DARK: f32 = 0.035;
const SIDEBAR_FROST_LIGHT: f32 = 0.08;
const PLAYER_FROST_DARK: f32 = 0.02;
const PLAYER_FROST_LIGHT: f32 = 0.12;
const HOVER_VEIL: f32 = 0.06;
const SELECTED_VEIL: f32 = 0.10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Beneath {
    ShadedPicture,
    Anything,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Glass {
    pub(crate) tint: Rgba,
    pub(crate) shine: f32,
    appearance: Appearance,
}

impl Glass {
    pub(crate) fn hardest_to_read_on(self) -> Rgba {
        match self.appearance {
            Appearance::Dark => frosted(self.tint, self.shine),
            Appearance::Light => self.tint,
        }
    }

    fn solid(self) -> Self {
        Self {
            tint: solid(self.tint),
            shine: NO_SHINE,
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
                shine: NO_SHINE,
                appearance,
            };
        }
        let tint = if palette.page_surface == TRANSPARENT {
            tint(palette.page_background, appearance, beneath)
        } else {
            palette.glass_bottom
        };
        let (frost, shine) = match (beneath, appearance) {
            (Beneath::ShadedPicture, Appearance::Dark) => (SIDEBAR_FROST_DARK, SIDEBAR_SHINE_DARK),
            (Beneath::ShadedPicture, Appearance::Light) => {
                (SIDEBAR_FROST_LIGHT, SIDEBAR_SHINE_LIGHT)
            }
            (Beneath::Anything, Appearance::Dark) => (PLAYER_FROST_DARK, NO_SHINE),
            (Beneath::Anything, Appearance::Light) => (PLAYER_FROST_LIGHT, NO_SHINE),
        };
        let glass = |a: f32| Glass {
            tint: frosted(Rgba { a, ..tint }, frost),
            shine,
            appearance,
        };
        let glass = match beneath {
            Beneath::ShadedPicture => glass(LEAST_ALPHA),
            Beneath::Anything => self.clearest(glass),
        };
        match self.finish {
            GlassFinish::Frosted => glass,
            GlassFinish::Solid => glass.solid(),
        }
    }

    pub(crate) fn on_glass(&self) -> Self {
        if self.palette.contrast.is_increased() || self.appearance == Appearance::Light {
            return *self;
        }
        Self {
            palette: self.palette.with_veiled_marks(),
            ..*self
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

impl Palette {
    pub(super) fn with_veiled_marks(self) -> Self {
        let veil = |a: f32| Rgba { a, ..self.text };
        Self {
            hover_background: veil(HOVER_VEIL),
            selected_background: veil(SELECTED_VEIL),
            ..self
        }
    }
}

fn tint(ground: Rgba, appearance: Appearance, beneath: Beneath) -> Rgba {
    match (appearance, beneath) {
        (Appearance::Dark, Beneath::ShadedPicture) => mix(ground, BLACK, SIDEBAR_DARK_SHARE),
        (Appearance::Dark, Beneath::Anything) => mix(ground, BLACK, PLAYER_DARK_SHARE),
        (Appearance::Light, _) => mix(ground, WHITE, LIGHT_SHARE),
    }
}

pub(super) fn frosted(tint: Rgba, white: f32) -> Rgba {
    let alpha = white + tint.a * (OPAQUE - white);
    Rgba {
        a: alpha,
        ..mix(solid(tint), WHITE, white / alpha.max(f32::EPSILON))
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
    const OPEN_OVER_PANE: f32 = 1.2;
    const HOVER_OVER_PANE: f32 = 1.1;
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
    fn the_open_entry_and_the_hovered_one_stand_out_on_the_dark_sidebar() {
        for theme in themes().filter(|theme| theme.appearance.is_dark()) {
            let palette = theme.on_glass().palette;
            let glass = theme.chrome_glass(Beneath::ShadedPicture);
            let ground = solid(theme.palette.page_ground());
            for pane in [glass.tint, frosted(glass.tint, glass.shine)] {
                let shown = mix(ground, solid(pane), pane.a);
                let marked = |fill: Rgba| mix(shown, solid(fill), fill.a);
                let open = marked(palette.selected_background);
                let hovered = marked(palette.hover_background);
                assert!(contrast(palette.text, open) >= SMALL_TEXT);
                for (fill, least) in [(open, OPEN_OVER_PANE), (hovered, HOVER_OVER_PANE)] {
                    let reached = contrast(fill, shown);
                    assert!(reached >= least, "{fill:?} on {shown:?}: {reached}");
                }
            }
        }
    }

    #[test]
    fn small_text_reads_on_the_open_entry() {
        for theme in themes() {
            let glass = theme.chrome_glass(Beneath::ShadedPicture).tint;
            let shown = mix(solid(theme.palette.page_ground()), solid(glass), glass.a);
            let palette = theme.on_glass().palette;
            let fill = palette.selected_background;
            let reached = contrast(palette.muted_text, mix(shown, solid(fill), fill.a));
            assert!(reached >= SMALL_TEXT, "{:?}: {reached}", theme.appearance);
        }
    }

    #[test]
    fn increased_contrast_keeps_its_own_marks_on_glass() {
        for appearance in APPEARANCES {
            let theme = plain(appearance, ContrastLevel::Increased);
            assert_eq!(theme.on_glass(), theme);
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
