use super::active::{ActiveTheme, Appearance, ButtonColors};
use super::color::{Rgba, TRANSPARENT};
use super::contrast::{BLACK, WHITE, contrast, mix};
use super::glass::{frosted, solid};

const READABLE: f32 = 4.55;
const GLASS_STEPS: u8 = 40;
const SHARE_STEPS: u8 = 24;
const OPAQUE: f32 = 1.0;
const CLEAREST_DARK: f32 = 0.84;
const CLEAREST_LIGHT: f32 = 0.80;
const DENSEST: f32 = 0.95;
const DARK_LIFT: f32 = 0.05;
const LIGHT_LIFT: f32 = 0.60;
const PLACES: [f32; STOPS] = [0.0, 0.42, 1.0];
const DARK_SHINE: [f32; STOPS] = [0.08, 0.02, 0.04];
const LIGHT_SHINE: [f32; STOPS] = [0.70, 0.45, 0.60];
const DARK_SCRIM: f32 = 0.46;
const LIGHT_SCRIM: f32 = 0.20;
const LIGHT_BUTTON_VEILS: [f32; STOPS] = [0.06, 0.10, 0.15];
const BEST_SHARE: f32 = 0.10;
const BEST_SELECTED_SHARE: f32 = 0.20;
const STOPS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PanelOver {
    Page,
    Scrim,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PanelGlass {
    pub(crate) stops: [(f32, Rgba); STOPS],
    hardest_behind: Rgba,
}

impl PanelGlass {
    fn hardest_to_read(&self) -> [Rgba; STOPS] {
        self.shown_over(self.hardest_behind)
    }

    fn shown_over(&self, behind: Rgba) -> [Rgba; STOPS] {
        self.stops.map(|(_, stop)| mix(behind, solid(stop), stop.a))
    }
}

impl ActiveTheme {
    pub(crate) fn panel_glass(&self, over: PanelOver) -> PanelGlass {
        let palette = &self.palette;
        let hardest_behind = self.hardest_behind(over);
        if palette.contrast.is_increased() {
            let [from, middle, to] = PLACES;
            return PanelGlass {
                stops: [
                    (from, palette.glass_top),
                    (middle, palette.glass_top),
                    (to, palette.glass_bottom),
                ],
                hardest_behind,
            };
        }
        let (clearest, shine, densest_tint) = match self.appearance {
            Appearance::Dark => (CLEAREST_DARK, DARK_SHINE, BLACK),
            Appearance::Light => (CLEAREST_LIGHT, LIGHT_SHINE, WHITE),
        };
        let tint = self.panel_tint();
        let glass = |share: f32| {
            let tint = Rgba {
                a: clearest + (DENSEST - clearest) * share,
                ..mix(tint, densest_tint, share)
            };
            PanelGlass {
                stops: [0, 1, 2].map(|stop| {
                    let shown = self.finish.applied_to(frosted(tint, shine[stop]));
                    (PLACES[stop], shown)
                }),
                hardest_behind,
            }
        };
        (0..=GLASS_STEPS)
            .map(|step| glass(f32::from(step) / f32::from(GLASS_STEPS)))
            .find(|glass| self.reads_on(glass))
            .unwrap_or_else(|| glass(OPAQUE))
    }

    pub(crate) fn panel_button_colors(&self) -> ButtonColors {
        let quiet = self.quiet_button_colors();
        if self.palette.contrast.is_increased() || self.appearance == Appearance::Dark {
            return quiet;
        }
        let [base, hover, active] = LIGHT_BUTTON_VEILS.map(|a| Rgba {
            a,
            ..self.palette.text
        });
        ButtonColors {
            base,
            hover,
            active,
            ..quiet
        }
    }

    pub(crate) fn scrim(&self) -> Rgba {
        if self.palette.contrast.theme().is_some() {
            return TRANSPARENT;
        }
        let a = match self.appearance {
            Appearance::Dark => DARK_SCRIM,
            Appearance::Light => LIGHT_SCRIM,
        };
        Rgba { a, ..BLACK }
    }

    pub(crate) fn best_result(&self, tones: &[Rgba], selected: bool) -> Rgba {
        let glass = self.panel_glass(PanelOver::Scrim);
        let palette = self.on_glass().palette;
        let marked = if selected {
            palette.selected_background
        } else {
            palette.hover_background
        };
        let Some(&tone) = tones.first() else {
            return marked;
        };
        if palette.contrast.is_increased() {
            return marked;
        }
        let most = if selected {
            BEST_SELECTED_SHARE
        } else {
            BEST_SHARE
        };
        (1..=SHARE_STEPS)
            .rev()
            .map(|step| Rgba {
                a: most * f32::from(step) / f32::from(SHARE_STEPS),
                ..tone
            })
            .find(|&fill| self.reads_marked(&glass, fill))
            .unwrap_or(marked)
    }

    fn panel_tint(&self) -> Rgba {
        let palette = &self.palette;
        if palette.page_surface != TRANSPARENT {
            return palette.glass_bottom;
        }
        let (toward, share) = match self.appearance {
            Appearance::Dark => (WHITE, DARK_LIFT),
            Appearance::Light => (WHITE, LIGHT_LIFT),
        };
        mix(solid(palette.page_background), toward, share)
    }

    fn hardest_behind(&self, over: PanelOver) -> Rgba {
        let hardest = match self.appearance {
            Appearance::Dark => WHITE,
            Appearance::Light => BLACK,
        };
        match over {
            PanelOver::Page => hardest,
            PanelOver::Scrim => self.under_scrim(hardest),
        }
    }

    fn under_scrim(&self, color: Rgba) -> Rgba {
        let scrim = self.scrim();
        mix(color, solid(scrim), scrim.a)
    }

    fn reads_on(&self, glass: &PanelGlass) -> bool {
        let marked = self.on_glass().palette.selected_background;
        glass
            .hardest_to_read()
            .into_iter()
            .all(|shown| self.reads(shown))
            && self.reads_marked(glass, marked)
    }

    fn reads_marked(&self, glass: &PanelGlass, mark: Rgba) -> bool {
        let [_, below @ ..] = glass.hardest_to_read();
        below
            .into_iter()
            .all(|shown| self.reads(mix(shown, solid(mark), mark.a)))
    }

    fn reads(&self, ground: Rgba) -> bool {
        [self.palette.text, self.palette.muted_text]
            .into_iter()
            .all(|ink| contrast(ink, ground) >= READABLE)
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::{AccentColor, WindowMaterial};

    use super::*;
    use crate::theme::palette::hex;
    use crate::theme::{ContrastLevel, GlassFinish, Tint};

    const SMALL_TEXT: f32 = 4.5;
    const BUTTON_OVER_PANEL: f32 = 1.1;
    const SEEN_THROUGH: f32 = 0.97;
    const TONES: [u32; 7] = [
        0xffff_ffff,
        0x0000_00ff,
        0xff00_00ff,
        0xffe6_00ff,
        0x0020_ffff,
        0x7a5c_4aff,
        0xf38f_49ff,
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

    fn assert_reads(theme: &ActiveTheme, ground: Rgba) {
        for ink in [theme.palette.text, theme.palette.muted_text] {
            let reached = contrast(ink, ground);
            assert!(
                reached >= SMALL_TEXT,
                "{:?} {ground:?}: {reached}",
                theme.appearance
            );
        }
    }

    #[test]
    fn small_text_reads_on_a_panel_with_any_color_behind_it() {
        for theme in themes() {
            for behind in TONES.map(hex) {
                let page = theme.panel_glass(PanelOver::Page).shown_over(behind);
                let scrim = theme
                    .panel_glass(PanelOver::Scrim)
                    .shown_over(theme.under_scrim(behind));
                for shown in page.into_iter().chain(scrim) {
                    assert_reads(&theme, shown);
                }
            }
        }
    }

    #[test]
    fn without_blur_a_panel_is_solid_and_reads() {
        for theme in themes() {
            let theme = theme.with_finish(GlassFinish::Solid);
            for over in [PanelOver::Page, PanelOver::Scrim] {
                for (_, stop) in theme.panel_glass(over).stops {
                    assert!((stop.a - OPAQUE).abs() < f32::EPSILON, "{stop:?}");
                    assert_reads(&theme, stop);
                }
            }
        }
    }

    #[test]
    fn the_selected_result_and_the_best_one_read_over_any_cover() {
        for theme in themes() {
            let glass = theme.panel_glass(PanelOver::Scrim);
            let tones = TONES.map(hex);
            let marks = std::iter::once(theme.on_glass().palette.selected_background)
                .chain(tones.into_iter().flat_map(|tone| {
                    [true, false].map(|selected| theme.best_result(&[tone], selected))
                }))
                .collect::<Vec<_>>();
            for behind in tones {
                let [_, below @ ..] = glass.shown_over(theme.under_scrim(behind));
                for (shown, mark) in below
                    .into_iter()
                    .flat_map(|shown| marks.iter().map(move |&mark| (shown, mark)))
                {
                    assert_reads(&theme, mix(shown, solid(mark), mark.a));
                }
            }
        }
    }

    #[test]
    fn the_buttons_of_a_light_panel_stand_out_and_read() {
        for theme in themes().filter(|theme| !theme.appearance.is_dark()) {
            let colors = theme.panel_button_colors();
            for shown in theme.panel_glass(PanelOver::Scrim).hardest_to_read() {
                let base = mix(shown, solid(colors.base), colors.base.a);
                assert!(contrast(base, shown) >= BUTTON_OVER_PANEL);
                assert!(contrast(colors.label, base) >= SMALL_TEXT);
            }
        }
    }

    #[test]
    fn the_page_shows_through_a_panel_once_the_window_has_color() {
        for theme in themes().filter(|theme| theme.palette.page_surface == TRANSPARENT) {
            for (_, stop) in theme.panel_glass(PanelOver::Page).stops {
                assert!(stop.a < SEEN_THROUGH, "{:?} {stop:?}", theme.appearance);
            }
        }
    }

    #[test]
    fn increased_contrast_has_solid_panels() {
        for appearance in APPEARANCES {
            let theme = plain(appearance, ContrastLevel::Increased);
            assert!(
                theme
                    .panel_glass(PanelOver::Page)
                    .stops
                    .iter()
                    .all(|(_, stop)| stop.a >= OPAQUE)
            );
            let orange = [hex(0xf38f_49ff)];
            assert_eq!(
                theme.best_result(&orange, true),
                theme.palette.selected_background
            );
        }
    }
}
