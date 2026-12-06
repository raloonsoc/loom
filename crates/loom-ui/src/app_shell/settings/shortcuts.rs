use gpui_kit::{AnyElement, Context, IntoElement};

use super::controls::{card, keycaps, row};
use crate::app_shell::AppShell;
use crate::keymap::SHORTCUTS;

const CARD_TITLE: &str = "Navigation";
const CARD_SUBTITLE: &str = "Work while the library window is focused";

impl AppShell {
    pub(super) fn render_shortcuts(cx: &Context<Self>) -> AnyElement {
        card(
            CARD_TITLE,
            CARD_SUBTITLE,
            SHORTCUTS
                .iter()
                .map(|shortcut| row(shortcut.label, None, keycaps(shortcut.keys, cx), cx)),
            cx,
        )
        .into_any_element()
    }
}
