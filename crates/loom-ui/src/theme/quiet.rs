use super::active::{ActiveTheme, Appearance, ButtonColors, InputColors};
use super::color::Rgba;
use super::contrast::{WHITE, mix};
use super::palette::Palette;

const DARK_VEILS: [f32; 3] = [0.11, 0.17, 0.22];
const LIGHT_VEILS: [f32; 3] = [0.62, 0.78, 0.90];
const DARK_TRACK: f32 = 0.12;
const DARK_SEGMENT: f32 = 0.20;
const LIGHT_TRACK: f32 = 0.085;
const CARD_VEIL: f32 = 0.05;
const CARD_LINE_VEIL: f32 = 0.08;
const DANGER_HOVER: f32 = 0.08;
const DANGER_ACTIVE: f32 = 0.14;
const EDGE: f32 = 1.0;
const THEME_EDGE: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SegmentColors {
    pub track: Rgba,
    pub selected: Rgba,
}

impl Palette {
    pub(crate) fn card_fill(&self) -> Rgba {
        if self.contrast.is_increased() {
            return self.surface;
        }
        self.veil(CARD_VEIL)
    }

    pub(crate) fn card_line(&self) -> Rgba {
        if self.contrast.is_increased() {
            return self.border;
        }
        self.veil(CARD_LINE_VEIL)
    }

    pub(crate) fn chip_fill(&self) -> Rgba {
        if self.contrast.is_increased() {
            return self.icon_surface;
        }
        self.veil(CARD_VEIL)
    }

    fn veil(&self, a: f32) -> Rgba {
        Rgba { a, ..self.text }
    }
}

impl ActiveTheme {
    pub(crate) fn segment_colors(&self) -> SegmentColors {
        let palette = &self.palette;
        if palette.contrast.is_increased() {
            return SegmentColors {
                track: self.outline_button_colors().base,
                selected: palette.hover_background,
            };
        }
        match self.appearance {
            Appearance::Dark => SegmentColors {
                track: Rgba {
                    a: DARK_TRACK,
                    ..WHITE
                },
                selected: Rgba {
                    a: DARK_SEGMENT,
                    ..WHITE
                },
            },
            Appearance::Light => SegmentColors {
                track: Rgba {
                    a: LIGHT_TRACK,
                    ..palette.text
                },
                selected: WHITE,
            },
        }
    }

    pub(crate) fn card_input_colors(&self) -> InputColors {
        let colors = self.input_colors();
        if self.palette.contrast.is_increased() || self.appearance == Appearance::Light {
            return colors;
        }
        InputColors {
            background: self.segment_colors().track,
            ..colors
        }
    }

    pub(crate) fn quiet_button_colors(&self) -> ButtonColors {
        if self.palette.contrast.is_increased() {
            return self.outline_button_colors();
        }
        let veils = match self.appearance {
            Appearance::Dark => DARK_VEILS,
            Appearance::Light => LIGHT_VEILS,
        };
        let [base, hover, active] = veils.map(|a| Rgba { a, ..WHITE });
        ButtonColors {
            base,
            hover,
            active,
            label: self.palette.text,
            hover_edge: None,
        }
    }

    pub(crate) fn danger_button_colors(&self) -> ButtonColors {
        let palette = &self.palette;
        let [base, hover, active] = if palette.contrast.is_increased() {
            [
                palette.surface,
                palette.danger_surface,
                palette.danger_surface,
            ]
        } else {
            [0.0, DANGER_HOVER, DANGER_ACTIVE]
                .map(|share| mix(palette.danger_surface, palette.danger, share))
        };
        ButtonColors {
            base,
            hover,
            active,
            label: palette.danger_text,
            hover_edge: self.outline_button_colors().hover_edge,
        }
    }

    pub(crate) const fn quiet_edge_width(&self) -> f32 {
        if self.palette.contrast.theme().is_some() {
            THEME_EDGE
        } else {
            EDGE
        }
    }

    pub(crate) const fn quiet_edge(&self) -> Rgba {
        if self.palette.contrast.is_increased() {
            self.input_colors().border
        } else {
            self.palette.border
        }
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::{AccentColor, WindowMaterial};

    use super::*;
    use crate::theme::contrast::contrast;
    use crate::theme::palette::hex;
    use crate::theme::{ContrastLevel, Tint};

    const SMALL_TEXT: f32 = 4.5;
    const INCREASED: f32 = 7.0;
    const TONES: [u32; 4] = [0xffff_ffff, 0xff00_00ff, 0x0020_ffff, 0x7a5c_4aff];

    fn plain(appearance: Appearance, contrast: ContrastLevel) -> ActiveTheme {
        ActiveTheme::new(
            appearance,
            WindowMaterial::Opaque,
            AccentColor::Theme,
            contrast,
        )
    }

    fn assert_reads(theme: &ActiveTheme, least: f32) {
        let colors = theme.danger_button_colors();
        for fill in [colors.base, colors.hover, colors.active] {
            let reached = contrast(colors.label, fill);
            assert!(reached >= least, "{:?}: {reached}", theme.appearance);
        }
    }

    #[test]
    fn a_button_that_deletes_can_be_read_over_any_cover() {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let theme = plain(appearance, ContrastLevel::Standard);
            assert_reads(&theme, SMALL_TEXT);
            for tone in TONES {
                assert_reads(&theme.tinted(&[hex(tone)], Tint::Glowing), SMALL_TEXT);
            }
            assert_reads(&plain(appearance, ContrastLevel::Increased), INCREASED);
        }
    }
}
