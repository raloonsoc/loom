use gpui_kit::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};

use super::controls::{card, keycaps, row};
use crate::app_shell::AppShell;
use crate::keymap::{PLAYBACK_SHORTCUTS, SHORTCUTS, Shortcut};

const NAVIGATION_TITLE: &str = "Navigation";
const NAVIGATION_SUBTITLE: &str = "Work while the library window is focused";
const PLAYBACK_TITLE: &str = "Playback";
const PLAYBACK_SUBTITLE: &str = "Work anywhere except while typing in a field";
const CARD_GAP: f32 = 24.0;

impl AppShell {
    pub(super) fn render_shortcuts(cx: &Context<Self>) -> AnyElement {
        let shortcuts_card = |title, subtitle, shortcuts: &[Shortcut]| {
            card(
                title,
                subtitle,
                shortcuts
                    .iter()
                    .map(|shortcut| row(shortcut.label, None, keycaps(shortcut.keys, cx), cx)),
                cx,
            )
        };
        div()
            .flex()
            .flex_col()
            .gap(px(CARD_GAP))
            .child(shortcuts_card(
                NAVIGATION_TITLE,
                NAVIGATION_SUBTITLE,
                &SHORTCUTS,
            ))
            .child(shortcuts_card(
                PLAYBACK_TITLE,
                PLAYBACK_SUBTITLE,
                &PLAYBACK_SHORTCUTS,
            ))
            .into_any_element()
    }
}
