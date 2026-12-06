use gpui_kit::{AnyElement, Context, IntoElement};
use loom_domain::Theme;

use super::controls::{Choice, card, row, segmented};
use crate::app_shell::AppShell;

const CARD_TITLE: &str = "Theme";
const CARD_SUBTITLE: &str = "Applies to every window";
const THEME_LABEL: &str = "Appearance";
const THEME_DESCRIPTION: &str = "System follows your operating system";
pub(super) const DARK_THEME_ID: &str = "theme-dark";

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
        card(
            CARD_TITLE,
            CARD_SUBTITLE,
            [row(
                THEME_LABEL,
                Some(THEME_DESCRIPTION),
                segmented(
                    &THEMES,
                    self.settings.theme,
                    |shell, theme, cx| {
                        shell.change_settings(|settings| settings.theme = theme, cx);
                    },
                    cx,
                ),
                cx,
            )],
            cx,
        )
        .into_any_element()
    }
}
