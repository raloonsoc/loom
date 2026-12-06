use gpui_kit::{AnyElement, Context, IntoElement};
use loom_domain::{MotionPreference, Theme, WindowMaterial};

use super::controls::{Choice, card, row, segmented};
use crate::app_shell::AppShell;
use crate::window_material::{offered_materials, usable_material};

const CARD_TITLE: &str = "Theme";
const CARD_SUBTITLE: &str = "Applies to every window";
const THEME_LABEL: &str = "Appearance";
const THEME_DESCRIPTION: &str = "System follows your operating system";
pub(super) const DARK_THEME_ID: &str = "theme-dark";
const MATERIAL_LABEL: &str = "Window";
const MATERIAL_DESCRIPTION: &str = "Let the desktop show through";
const FALLS_BACK_TO_BLURRED: &str = "Not available on this system, so Loom blurs instead";
const FALLS_BACK_TO_OPAQUE: &str = "Transparency is off on this system, so Loom stays opaque";
pub(super) const OPAQUE_MATERIAL_ID: &str = "material-opaque";
pub(super) const BLURRED_MATERIAL_ID: &str = "material-blurred";
const MOTION_LABEL: &str = "Animations";
const MOTION_DESCRIPTION: &str = "System follows your accessibility settings";
pub(super) const ALWAYS_ANIMATE_ID: &str = "motion-always";
pub(super) const REDUCED_MOTION_ID: &str = "motion-reduced";

const MOTIONS: [Choice<MotionPreference>; 3] = [
    Choice {
        value: MotionPreference::System,
        id: "motion-system",
        label: "System",
    },
    Choice {
        value: MotionPreference::Always,
        id: ALWAYS_ANIMATE_ID,
        label: "Always",
    },
    Choice {
        value: MotionPreference::Reduced,
        id: REDUCED_MOTION_ID,
        label: "Reduced",
    },
];

const MATERIALS: [Choice<WindowMaterial>; 4] = [
    Choice {
        value: WindowMaterial::Opaque,
        id: OPAQUE_MATERIAL_ID,
        label: "Opaque",
    },
    Choice {
        value: WindowMaterial::Blurred,
        id: BLURRED_MATERIAL_ID,
        label: "Blurred",
    },
    Choice {
        value: WindowMaterial::Mica,
        id: "material-mica",
        label: "Mica",
    },
    Choice {
        value: WindowMaterial::Glass,
        id: "material-glass",
        label: "Glass",
    },
];

const THEMES: [Choice<Theme>; 3] = [
    Choice {
        value: Theme::Light,
        id: "theme-light",
        label: "Light",
    },
    Choice {
        value: Theme::Dark,
        id: DARK_THEME_ID,
        label: "Dark",
    },
    Choice {
        value: Theme::System,
        id: "theme-system",
        label: "System",
    },
];

impl AppShell {
    pub(super) fn render_appearance(&self, cx: &Context<Self>) -> AnyElement {
        let chosen = self.settings.window_material;
        let material_description = match usable_material(chosen) {
            usable if usable == chosen => MATERIAL_DESCRIPTION,
            WindowMaterial::Opaque => FALLS_BACK_TO_OPAQUE,
            WindowMaterial::Blurred | WindowMaterial::Mica | WindowMaterial::Glass => {
                FALLS_BACK_TO_BLURRED
            }
        };
        let looks = [
            row(
                THEME_LABEL,
                Some(THEME_DESCRIPTION),
                segmented(
                    THEMES,
                    self.settings.theme,
                    |shell, theme, window, cx| {
                        shell.change_look(|settings| settings.theme = theme, window, cx);
                    },
                    cx,
                ),
                cx,
            ),
            row(
                MATERIAL_LABEL,
                Some(material_description),
                segmented(
                    MATERIALS
                        .into_iter()
                        .filter(|choice| offered_materials().contains(&choice.value)),
                    chosen,
                    |shell, material, window, cx| {
                        shell.change_look(
                            |settings| settings.window_material = material,
                            window,
                            cx,
                        );
                    },
                    cx,
                ),
                cx,
            ),
            row(
                MOTION_LABEL,
                Some(MOTION_DESCRIPTION),
                segmented(
                    MOTIONS,
                    self.settings.motion,
                    |shell, motion, window, cx| {
                        shell.change_look(|settings| settings.motion = motion, window, cx);
                    },
                    cx,
                ),
                cx,
            ),
        ];
        card(
            CARD_TITLE,
            CARD_SUBTITLE,
            looks.into_iter().chain(self.render_accent_rows(cx)),
            cx,
        )
        .into_any_element()
    }
}
