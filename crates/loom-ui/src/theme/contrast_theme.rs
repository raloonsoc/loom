use rune::{Color, SystemContrast};

use super::active::{Appearance, ButtonColors, InputColors};
use super::color::{Rgba, TRANSPARENT};
use super::contrast::luminance;
use super::contrast_level::ContrastLevel;
use super::palette::{BackdropInk, Palette};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContrastTheme {
    pub window: Rgba,
    pub text: Rgba,
    pub highlight: Rgba,
    pub highlight_text: Rgba,
    pub disabled: Rgba,
    pub button: Rgba,
    pub button_text: Rgba,
    pub link: Rgba,
}

impl From<SystemContrast> for ContrastTheme {
    fn from(colors: SystemContrast) -> Self {
        Self {
            window: colors.window.into(),
            text: colors.text.into(),
            highlight: colors.highlight.into(),
            highlight_text: colors.highlight_text.into(),
            disabled: colors.disabled.into(),
            button: colors.button.into(),
            button_text: colors.button_text.into(),
            link: colors.link.into(),
        }
    }
}

impl ContrastTheme {
    #[must_use]
    pub fn appearance(&self) -> Appearance {
        if luminance(self.window) < luminance(self.text) {
            Appearance::Dark
        } else {
            Appearance::Light
        }
    }

    #[must_use]
    pub const fn palette(self) -> Palette {
        Palette {
            page_background: self.window,
            page_surface: self.window,
            surface: self.window,
            chrome_line: self.text,
            border: self.text,
            icon_surface: self.window,
            text: self.text,
            muted_text: self.text,
            danger: self.text,
            danger_surface: self.window,
            danger_border: self.text,
            danger_text: self.text,
            warning: self.text,
            warning_surface: self.window,
            warning_border: self.text,
            warning_text: self.text,
            sidebar_background: self.window,
            selected_background: self.window,
            hover_background: self.window,
            playing_accent: self.text,
            positive_surface: self.window,
            raised_surface: self.window,
            sheet_surface: self.window,
            sheet_panel: self.window,
            switch_on: self.highlight,
            switch_off: self.text,
            switch_knob: self.window,
            glass_top: self.window,
            glass_bottom: self.window,
            glass_edge: self.text,
            glass_highlight: TRANSPARENT,
            shadow: TRANSPARENT,
            shadow_near: TRANSPARENT,
            line_track: self.window,
            muted_control: self.text,
            accent: self.highlight,
            on_accent: self.highlight_text,
            backdrop_ink: BackdropInk {
                muted_text: self.text,
                muted_control: self.text,
                playing_accent: self.text,
            },
            contrast: ContrastLevel::Theme(self),
        }
    }

    const fn unavailable(self) -> Self {
        Self {
            text: self.disabled,
            highlight: self.disabled,
            highlight_text: self.window,
            button: self.window,
            button_text: self.disabled,
            link: self.disabled,
            ..self
        }
    }

    pub(super) const fn button_colors(self) -> ButtonColors {
        ButtonColors {
            base: self.highlight,
            hover: self.highlight,
            active: self.highlight,
            label: self.highlight_text,
            hover_edge: Some(self.text),
        }
    }

    pub(super) const fn outline_button_colors(self) -> ButtonColors {
        ButtonColors {
            base: self.button,
            hover: self.button,
            active: self.button,
            label: self.button_text,
            hover_edge: Some(self.highlight),
        }
    }

    pub(super) const fn input_colors(self) -> InputColors {
        InputColors {
            background: self.window,
            border: self.text,
            foreground: self.text,
            placeholder: self.text,
            ring: self.highlight,
        }
    }

    pub(super) const fn disabled_input_colors(self) -> InputColors {
        self.unavailable().input_colors()
    }
}

impl Palette {
    pub(crate) const fn unavailable(self, faded: f32) -> (Self, f32) {
        match self.contrast {
            ContrastLevel::Theme(theme) => (theme.unavailable().palette(), 1.0),
            ContrastLevel::Standard | ContrastLevel::Increased => (self, faded),
        }
    }

    pub(crate) fn drop_shadow(&self, ink: f32) -> Color {
        match self.contrast {
            ContrastLevel::Theme(_) => Color::TRANSPARENT,
            ContrastLevel::Standard | ContrastLevel::Increased => Color::BLACK.alpha(ink),
        }
    }

    pub(crate) const fn accent_text(&self) -> Rgba {
        match self.contrast {
            ContrastLevel::Theme(theme) => theme.text,
            ContrastLevel::Standard | ContrastLevel::Increased => self.accent,
        }
    }

    pub(crate) const fn link(&self, resting: Rgba) -> Rgba {
        match self.contrast {
            ContrastLevel::Theme(theme) => theme.link,
            ContrastLevel::Standard | ContrastLevel::Increased => resting,
        }
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use rune::{Color, SystemContrast};

    pub(crate) fn aquatic() -> SystemContrast {
        SystemContrast {
            window: Color::srgb(0x0020_2020),
            text: Color::srgb(0x00ff_ffff),
            highlight: Color::srgb(0x008e_e3f0),
            highlight_text: Color::srgb(0x0026_3b50),
            disabled: Color::srgb(0x00a6_a6a6),
            button: Color::srgb(0x0020_2020),
            button_text: Color::srgb(0x00ff_ffff),
            link: Color::srgb(0x0075_e9fc),
        }
    }

    pub(crate) fn desert() -> SystemContrast {
        SystemContrast {
            window: Color::srgb(0x00ff_faef),
            text: Color::srgb(0x003d_3d3d),
            highlight: Color::srgb(0x0090_3909),
            highlight_text: Color::srgb(0x00ff_f5e3),
            disabled: Color::srgb(0x006d_6d6d),
            button: Color::srgb(0x00ff_faef),
            button_text: Color::srgb(0x003d_3d3d),
            link: Color::srgb(0x001c_5e75),
        }
    }

    const TOLERANCE: f32 = 1e-4;

    pub(crate) fn belongs(color: Color, theme: &SystemContrast) -> bool {
        [
            theme.window,
            theme.text,
            theme.highlight,
            theme.highlight_text,
            theme.disabled,
            theme.button,
            theme.button_text,
            theme.link,
        ]
        .into_iter()
        .any(|allowed| same_color(color, allowed))
    }

    pub(crate) fn same_color(first: Color, second: Color) -> bool {
        [
            first.r - second.r,
            first.g - second.g,
            first.b - second.b,
            first.a - second.a,
        ]
        .into_iter()
        .all(|difference| difference.abs() < TOLERANCE)
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::{AccentColor, Hue, WindowMaterial};

    use super::samples::{aquatic, belongs, desert};
    use super::*;
    use crate::theme::active::ActiveTheme;

    const INK: f32 = 0.5;

    fn active(theme: SystemContrast, appearance: Appearance) -> ActiveTheme {
        ActiveTheme::new(
            appearance,
            WindowMaterial::Glass,
            AccentColor::Swatch(Hue::Pink),
            ContrastLevel::Theme(theme.into()),
        )
    }

    #[test]
    fn the_theme_decides_between_light_and_dark_and_keeps_the_window_opaque() {
        for (theme, expected) in [(aquatic(), Appearance::Dark), (desert(), Appearance::Light)] {
            for system in [Appearance::Light, Appearance::Dark] {
                let active = active(theme, system);
                assert_eq!(active.appearance, expected);
                assert_eq!(active.material, WindowMaterial::Opaque);
            }
        }
    }

    #[test]
    fn the_accent_of_loom_has_no_effect() {
        let palette = active(aquatic(), Appearance::Dark).palette;
        let theme = ContrastTheme::from(aquatic());

        assert_eq!(palette.accent, theme.highlight);
        assert_eq!(palette.on_accent, theme.highlight_text);
    }

    #[test]
    fn buttons_and_fields_use_the_theme_in_every_state() {
        for theme in [aquatic(), desert()] {
            let active = active(theme, Appearance::Light);
            for button in [active.button_colors(), active.outline_button_colors()] {
                let edge = button.hover_edge;
                for color in [button.base, button.hover, button.active, button.label]
                    .into_iter()
                    .chain(edge)
                {
                    assert!(belongs(color.into(), &theme), "{color:?}");
                }
                assert_ne!(edge, Some(button.base), "hover shows");
            }
            for input in [active.input_colors(), active.disabled_input_colors()] {
                for color in [
                    input.background,
                    input.border,
                    input.foreground,
                    input.placeholder,
                    input.ring,
                ] {
                    assert!(belongs(color.into(), &theme), "{color:?}");
                }
            }
            assert!(belongs(active.focus_ring().into(), &theme));
        }
    }

    #[test]
    fn unavailable_controls_use_the_disabled_colour_without_fading() {
        let theme = ContrastTheme::from(aquatic());
        let (palette, opacity) = theme.palette().unavailable(INK);

        assert!((opacity - 1.0).abs() < f32::EPSILON);
        for color in [palette.text, palette.border, palette.accent] {
            assert_eq!(color, theme.disabled);
        }
        assert_eq!(palette.surface, theme.window);

        let (standard, faded) = crate::LIGHT.unavailable(INK);
        assert_eq!(standard, crate::LIGHT);
        assert!((faded - INK).abs() < f32::EPSILON);
    }

    #[test]
    fn a_contrast_theme_has_no_shadows_or_gradients() {
        let palette = ContrastTheme::from(aquatic()).palette();

        for shadow in [palette.shadow, palette.shadow_near, palette.glass_highlight] {
            assert_eq!(shadow, TRANSPARENT);
        }
        assert_eq!(palette.drop_shadow(INK), Color::TRANSPARENT);
        assert_eq!(crate::LIGHT.drop_shadow(INK), Color::BLACK.alpha(INK));
        assert_eq!(palette.glass_top, palette.glass_bottom);
    }
}
