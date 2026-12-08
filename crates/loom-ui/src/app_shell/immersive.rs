use gpui_kit::{AnyElement, App, Context, Entity, Subscription};

use super::cover_cache::CoverCache;
use super::library::LibraryContent;
use super::player_bar::Sheet;
use super::{AppShell, Screen};

impl AppShell {
    pub(super) fn immersive(&self, cx: &App) -> bool {
        match &self.screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser.sheet(cx) != Sheet::Closed,
            Screen::Library { .. } | Screen::Connect(_) => false,
        }
    }

    pub(super) fn observe_backdrop_colors(
        covers: &Entity<CoverCache>,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.observe(covers, |shell, _, cx| {
            if shell.immersive(cx) {
                cx.notify();
            }
        })
    }

    pub(super) fn window_backdrop(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return None;
        };
        let bar = browser.player_bar.clone()?;
        bar.update(cx, |bar, cx| bar.render_window_backdrop(cx))
    }
}
