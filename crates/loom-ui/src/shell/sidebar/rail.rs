use std::time::Duration;

use loom_domain::SidebarMode;
use rune::{Anim, Curve, Cx, El, Side, Tx, row};

use super::SIDEBAR_PADDING;
use crate::shell::Shell;
use crate::shell::chrome::page_left;
use crate::shell::title_bar::TRAFFIC_LIGHTS_WIDTH;
use crate::visual::easing::EASE_OUT_QUINT;

pub(in crate::shell) const TOGGLE_SIDEBAR_ID: &str = "toggle-sidebar";
pub(in crate::shell) const SIDEBAR_WIDTH: f32 = 224.0;
const COMPACT_ENTRY_WIDTH: f32 = TRAFFIC_LIGHTS_WIDTH;
pub(super) const COMPACT_WIDTH: f32 = COMPACT_ENTRY_WIDTH + 2.0 * SIDEBAR_PADDING;
const SLIDE: Duration = Duration::from_millis(240);

pub(in crate::shell) const fn width(mode: SidebarMode) -> f32 {
    match mode {
        SidebarMode::Expanded => SIDEBAR_WIDTH,
        SidebarMode::Compact => COMPACT_WIDTH,
    }
}

pub(in crate::shell) const fn toggle_label(mode: SidebarMode) -> &'static str {
    match mode {
        SidebarMode::Expanded => "Collapse sidebar",
        SidebarMode::Compact => "Expand sidebar",
    }
}

pub(in crate::shell) fn slide() -> Anim {
    Curve::tween(SLIDE.as_secs_f32(), EASE_OUT_QUINT).into()
}

pub(in crate::shell) fn icon_slot(
    entry: &str,
    mode: SidebarMode,
    icon_width: f32,
    entry_inset: f32,
    icon: El,
) -> El {
    let width = match mode {
        SidebarMode::Expanded => icon_width,
        SidebarMode::Compact => COMPACT_ENTRY_WIDTH - 2.0 * entry_inset,
    };
    row()
        .key(format!("{entry}-slot"))
        .shrink_by(0.0)
        .justify_center()
        .animated_width(width, slide())
        .child(icon)
}

pub(in crate::shell) fn named(entry: El, mode: SidebarMode, name: &str) -> El {
    let entry = entry.role("button").label(name);
    match mode {
        SidebarMode::Expanded => entry,
        SidebarMode::Compact => entry.help(name).help_side(Side::Right),
    }
}

impl Shell {
    pub(in crate::shell) fn toggle_sidebar(&mut self, tx: &mut Tx) {
        if self
            .browser()
            .is_some_and(|browser| browser.playlist_shelf.naming)
        {
            self.cancel_playlist_naming(tx);
        }
        self.change_settings(|settings| settings.sidebar = settings.sidebar.toggled());
    }

    pub(in crate::shell) fn page_width(&self, cx: &Cx<Self>) -> f32 {
        cx.window_width() - page_left(self.settings.sidebar)
    }
}
