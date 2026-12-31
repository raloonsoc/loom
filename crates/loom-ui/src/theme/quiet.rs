use super::active::{ActiveTheme, Appearance, ButtonColors};
use super::color::Rgba;
use super::contrast::WHITE;

const DARK_VEILS: [f32; 3] = [0.11, 0.17, 0.22];
const LIGHT_VEILS: [f32; 3] = [0.62, 0.78, 0.90];
const EDGE: f32 = 1.0;
const THEME_EDGE: f32 = 2.0;

impl ActiveTheme {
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
