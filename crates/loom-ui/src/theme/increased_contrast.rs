use loom_domain::ContrastPreference;

use super::active::Appearance;
use super::color::Rgba;
use super::contrast::{BLACK, WHITE, contrast_between, luminance, mix, readable_on};
use super::palette::{BackdropInk, Palette};

const TEXT_CONTRAST: f32 = 7.0;
const SHAPE_CONTRAST: f32 = 3.0;
const STEPS: u8 = 20;
const STEP: f32 = 1.0 / STEPS as f32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContrastLevel {
    #[default]
    Standard,
    Increased,
}

impl ContrastLevel {
    #[must_use]
    pub const fn resolve(preference: ContrastPreference, system_increased: bool) -> Self {
        match (preference, system_increased) {
            (ContrastPreference::Increased, _) | (ContrastPreference::System, true) => {
                Self::Increased
            }
            (ContrastPreference::Standard, _) | (ContrastPreference::System, false) => {
                Self::Standard
            }
        }
    }

    #[must_use]
    pub const fn is_increased(self) -> bool {
        matches!(self, Self::Increased)
    }
}

struct Ground<const SURFACES: usize> {
    toward: Rgba,
    surfaces: [f32; SURFACES],
}

impl<const SURFACES: usize> Ground<SURFACES> {
    fn new(toward: Rgba, surfaces: [Rgba; SURFACES]) -> Self {
        Self {
            toward,
            surfaces: surfaces.map(luminance),
        }
    }

    fn reach(&self, color: Rgba, minimum: f32) -> Rgba {
        let color = opaque(color);
        (0..=STEPS)
            .map(|step| mix(color, self.toward, f32::from(step) * STEP))
            .find(|&candidate| {
                let candidate = luminance(candidate);
                self.surfaces
                    .iter()
                    .all(|&surface| contrast_between(candidate, surface) >= minimum)
            })
            .unwrap_or(self.toward)
    }

    fn text(&self, color: Rgba) -> Rgba {
        self.reach(color, TEXT_CONTRAST)
    }

    fn shape(&self, color: Rgba) -> Rgba {
        self.reach(color, SHAPE_CONTRAST)
    }
}

const fn opaque(color: Rgba) -> Rgba {
    Rgba { a: 1.0, ..color }
}

pub(crate) fn readable_under_white(color: Rgba) -> Rgba {
    Ground::new(BLACK, [WHITE]).text(color)
}

impl Palette {
    pub(crate) const fn hover_opacity(&self, faded: f32) -> f32 {
        if self.contrast.is_increased() {
            1.0
        } else {
            faded
        }
    }

    #[must_use]
    pub fn with_increased_contrast(self, appearance: Appearance) -> Self {
        let toward = match appearance {
            Appearance::Light => BLACK,
            Appearance::Dark => WHITE,
        };
        let glass_top = opaque(self.glass_top);
        let glass_bottom = opaque(self.glass_bottom);
        let ground = Ground::new(
            toward,
            [
                self.page_background,
                self.surface,
                self.sidebar_background,
                self.sheet_surface,
                self.sheet_panel,
                self.icon_surface,
                self.hover_background,
                self.selected_background,
                self.raised_surface,
                self.positive_surface,
                self.danger_surface,
                self.warning_surface,
                glass_top,
                glass_bottom,
            ],
        );
        let accent = ground.text(self.accent);
        let switch_on = ground.text(self.switch_on);
        Self {
            border: ground.shape(self.border),
            text: ground.text(self.text),
            muted_text: ground.text(self.muted_text),
            danger: ground.shape(self.danger),
            danger_border: ground.shape(self.danger_border),
            danger_text: ground.text(self.danger_text),
            warning: ground.shape(self.warning),
            warning_border: ground.shape(self.warning_border),
            warning_text: ground.text(self.warning_text),
            playing_accent: ground.text(self.playing_accent),
            switch_on,
            switch_off: ground.shape(self.switch_off),
            switch_knob: readable_on(switch_on),
            glass_top,
            glass_bottom,
            glass_edge: ground.shape(self.border),
            line_track: ground.shape(self.border),
            muted_control: ground.shape(self.muted_control),
            accent,
            on_accent: readable_on(accent),
            backdrop_ink: BackdropInk {
                muted_text: ground.text(self.backdrop_ink.muted_text),
                muted_control: ground.shape(self.backdrop_ink.muted_control),
                playing_accent: ground.text(self.backdrop_ink.playing_accent),
            },
            contrast: ContrastLevel::Increased,
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::{AccentColor, HexColor, Hue, WindowMaterial};

    use super::*;
    use crate::theme::active::ActiveTheme;
    use crate::theme::contrast::{WHITE, contrast};

    const TEXT: f32 = 7.0;
    const SHAPE: f32 = 3.0;
    const CUSTOM_ACCENTS: [&str; 6] = [
        "#ffffff", "#000000", "#808080", "#ffff00", "#0000ff", "#7f3f00",
    ];
    const APPEARANCES: [Appearance; 2] = [Appearance::Light, Appearance::Dark];

    fn accents() -> impl Iterator<Item = AccentColor> {
        let custom = CUSTOM_ACCENTS.map(|value| {
            let Ok(color) = value.parse::<HexColor>() else {
                unreachable!("{value} is a color");
            };
            AccentColor::Custom(color)
        });
        std::iter::once(AccentColor::Theme)
            .chain(Hue::ALL.map(AccentColor::Swatch))
            .chain(custom)
    }

    fn increased() -> impl Iterator<Item = ActiveTheme> {
        APPEARANCES.into_iter().flat_map(|appearance| {
            accents().map(move |accent| {
                ActiveTheme::new(
                    appearance,
                    WindowMaterial::Glass,
                    accent,
                    ContrastLevel::Increased,
                )
            })
        })
    }

    fn surfaces(palette: &Palette) -> [(&'static str, Rgba); 12] {
        [
            ("page", palette.page_background),
            ("surface", palette.surface),
            ("sidebar", palette.sidebar_background),
            ("sheet", palette.sheet_surface),
            ("sheet panel", palette.sheet_panel),
            ("icon", palette.icon_surface),
            ("hover", palette.hover_background),
            ("selected", palette.selected_background),
            ("raised", palette.raised_surface),
            ("playing", palette.positive_surface),
            ("glass top", palette.glass_top),
            ("glass bottom", palette.glass_bottom),
        ]
    }

    #[track_caller]
    fn assert_reaches(theme: &ActiveTheme, name: &str, color: Rgba, on: Rgba, minimum: f32) {
        let what = format!("{name} in {:?} with {:?}", theme.appearance, theme.accent);
        assert!(
            (color.a - 1.0).abs() < f32::EPSILON,
            "{what} is see-through"
        );
        assert!((on.a - 1.0).abs() < f32::EPSILON, "{what} is on glass");
        let reached = contrast(color, on);
        assert!(reached >= minimum, "{what} only reaches {reached}");
    }

    #[test]
    fn text_reaches_seven_to_one_on_every_surface() {
        for theme in increased() {
            let palette = &theme.palette;
            for (surface, on) in surfaces(palette) {
                for (name, color) in [
                    ("text", palette.text),
                    ("muted text", palette.muted_text),
                    ("playing title", palette.playing_accent),
                    ("accent text", palette.accent),
                    ("danger text", palette.danger_text),
                ] {
                    assert_reaches(&theme, &format!("{name} on {surface}"), color, on, TEXT);
                }
            }
        }
    }

    #[test]
    fn text_reaches_seven_to_one_on_coloured_fills() {
        for theme in increased() {
            let palette = &theme.palette;
            for (name, color, on) in [
                ("accent label", palette.on_accent, palette.accent),
                ("danger text", palette.danger_text, palette.danger_surface),
                (
                    "warning text",
                    palette.warning_text,
                    palette.warning_surface,
                ),
            ] {
                assert_reaches(&theme, name, color, on, TEXT);
            }
            let button = theme.button_colors();
            for (name, fill) in [
                ("button", button.base),
                ("hovered button", button.hover),
                ("pressed button", button.active),
            ] {
                assert_reaches(&theme, name, button.label, fill, TEXT);
            }
        }
    }

    #[test]
    fn borders_and_controls_reach_three_to_one_on_every_surface() {
        for theme in increased() {
            let palette = &theme.palette;
            for (surface, on) in surfaces(palette) {
                for (name, color) in [
                    ("border", palette.border),
                    ("glass edge", palette.glass_edge),
                    ("slider track", palette.line_track),
                    ("resting control", palette.muted_control),
                    ("switch off", palette.switch_off),
                    ("switch on", palette.switch_on),
                    ("danger mark", palette.danger),
                    ("danger border", palette.danger_border),
                    ("warning mark", palette.warning),
                    ("warning border", palette.warning_border),
                    ("focus ring", theme.focus_ring()),
                ] {
                    assert_reaches(&theme, &format!("{name} on {surface}"), color, on, SHAPE);
                }
            }
            for (name, color, on) in [
                ("knob when on", palette.switch_knob, palette.switch_on),
                ("knob when off", palette.switch_knob, palette.switch_off),
                ("danger mark", palette.danger, palette.danger_surface),
                (
                    "danger border",
                    palette.danger_border,
                    palette.danger_surface,
                ),
                ("warning mark", palette.warning, palette.warning_surface),
                (
                    "warning border",
                    palette.warning_border,
                    palette.warning_surface,
                ),
            ] {
                assert_reaches(&theme, name, color, on, SHAPE);
            }
        }
    }

    #[test]
    fn controls_only_fade_on_hover_with_standard_contrast() {
        let faded = 0.6;
        for (contrast, expected) in [
            (ContrastLevel::Standard, faded),
            (ContrastLevel::Increased, 1.0),
        ] {
            let theme = ActiveTheme::new(
                Appearance::Dark,
                WindowMaterial::Opaque,
                AccentColor::Theme,
                contrast,
            );
            assert!((theme.palette.hover_opacity(faded) - expected).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn text_fields_stand_out_from_the_page_and_stay_readable() {
        for theme in increased() {
            let input = theme.input_colors();
            for (name, color, minimum) in [
                ("field text", input.foreground, TEXT),
                ("placeholder", input.placeholder, TEXT),
                ("field border", input.border, SHAPE),
                ("field ring", input.ring, SHAPE),
            ] {
                assert_reaches(&theme, name, color, input.background, minimum);
            }
        }
    }

    #[test]
    fn an_accent_that_already_stands_out_keeps_its_exact_colour() {
        let color = "#003366";
        let Ok(hex) = color.parse::<HexColor>() else {
            unreachable!("{color} is a color");
        };
        let theme = |contrast| {
            ActiveTheme::new(
                Appearance::Light,
                WindowMaterial::Opaque,
                AccentColor::Custom(hex),
                contrast,
            )
        };

        assert_eq!(
            theme(ContrastLevel::Increased).palette.accent,
            theme(ContrastLevel::Standard).palette.accent
        );
    }

    #[test]
    fn an_adjusted_accent_keeps_its_hue() {
        let theme = ActiveTheme::new(
            Appearance::Light,
            WindowMaterial::Opaque,
            AccentColor::Swatch(Hue::Yellow),
            ContrastLevel::Increased,
        );
        let accent = theme.palette.accent;

        assert!(accent.r > accent.g && accent.g > accent.b, "{accent:?}");
    }

    #[test]
    fn a_tile_under_white_text_is_only_darkened_when_needed() {
        let bright = Rgba {
            r: 0.95,
            g: 0.54,
            b: 0.36,
            a: 1.0,
        };
        let deep = Rgba {
            r: 0.05,
            g: 0.1,
            b: 0.2,
            a: 1.0,
        };

        assert!(contrast(WHITE, readable_under_white(bright)) >= TEXT);
        assert_eq!(readable_under_white(deep), deep);
    }

    #[test]
    fn the_preference_decides_and_system_follows_the_operating_system() {
        let cases = [
            (ContrastPreference::System, false, ContrastLevel::Standard),
            (ContrastPreference::System, true, ContrastLevel::Increased),
            (ContrastPreference::Standard, true, ContrastLevel::Standard),
            (
                ContrastPreference::Increased,
                false,
                ContrastLevel::Increased,
            ),
        ];

        for (preference, system, expected) in cases {
            assert_eq!(ContrastLevel::resolve(preference, system), expected);
        }
    }
}
