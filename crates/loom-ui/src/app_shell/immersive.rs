use gpui_kit::{AnyElement, Context, Entity, Rgba, Subscription};

use super::AppShell;
use super::cover_cache::CoverCache;
use super::player_bar::PlayerBar;
use crate::theme::over_backdrop;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Immersion {
    pub(super) shown: f32,
    pub(super) backdrop: bool,
    pub(super) moving: bool,
}

impl Immersion {
    pub(super) fn level(self) -> f32 {
        if self.backdrop { self.shown } else { 0.0 }
    }

    pub(super) fn chrome(self, color: Rgba) -> Rgba {
        over_backdrop(color, self.level())
    }

    pub(super) fn covers_page(self) -> bool {
        self.shown >= 1.0
    }
}

impl AppShell {
    pub(super) fn immersion(&self, cx: &mut Context<Self>) -> Immersion {
        self.player_bar()
            .cloned()
            .map_or_else(Immersion::default, |bar| {
                bar.update(cx, PlayerBar::update_immersion)
            })
    }

    pub(super) fn observe_backdrop_colors(
        covers: &Entity<CoverCache>,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.observe(covers, |shell, _, cx| {
            let open = shell
                .player_bar()
                .is_some_and(|bar| bar.read(cx).immersion.shown > 0.0);
            if open {
                cx.notify();
            }
        })
    }

    pub(super) fn window_backdrop(
        &self,
        immersion: Immersion,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let bar = self.player_bar()?.clone();
        bar.update(cx, |bar, cx| bar.render_window_backdrop(immersion, cx))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;

    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, ElementId, Pixels, TestAppContext};

    use crate::app_shell::page_transition::PAGE_ENTRANCE;
    use crate::app_shell::player_bar::tests::{start_first_track, start_first_track_from};
    use crate::app_shell::player_bar::{
        BACKDROP_ID, COLLAPSE_ID, EXPAND_ID, SHEET_ID, SHEET_SLIDE, TRACK_REVEAL, TRACK_REVEAL_ID,
    };
    use crate::app_shell::test_support::{FakeConnector, FakeLibrary, OpenedAlbum, click};

    fn top_of(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        id: impl Into<ElementId>,
    ) -> Option<Pixels> {
        let id = id.into();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(id).map(|element| element.bounds().top())
        })
        .ok()
        .flatten()
    }

    fn wait(cx: &mut TestAppContext, time: std::time::Duration) {
        cx.executor().advance_clock(time);
        cx.run_until_parked();
    }

    fn playing(cx: &mut TestAppContext) -> Option<OpenedAlbum> {
        let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_track_covers()));
        let (opened, _bar) = start_first_track_from(cx, connector)?;
        wait(cx, PAGE_ENTRANCE);
        Some(opened)
    }

    fn expand(cx: &mut TestAppContext, opened: &OpenedAlbum) -> Option<()> {
        click(cx, opened.window, EXPAND_ID)?;
        top_of(cx, opened.window, SHEET_ID)?;
        wait(cx, SHEET_SLIDE.max(TRACK_REVEAL));
        Some(())
    }

    fn reveal_offset(cx: &mut TestAppContext, window: AnyWindowHandle) -> Option<Pixels> {
        let sheet = top_of(cx, window, SHEET_ID)?;
        top_of(cx, window, TRACK_REVEAL_ID).map(|reveal| reveal - sheet)
    }

    #[gpui::test]
    fn collapsing_the_sheet_does_not_replay_the_track_reveal(cx: &mut TestAppContext) {
        let opened = playing(cx);
        assert!(opened.is_some(), "a track plays");
        let Some(opened) = opened else { return };
        assert!(expand(cx, &opened).is_some(), "the sheet opens");
        let settled = reveal_offset(cx, opened.window);

        assert!(click(cx, opened.window, COLLAPSE_ID).is_some());

        assert!(settled.is_some());
        assert_eq!(reveal_offset(cx, opened.window), settled);
    }

    fn backdrop_level(cx: &mut TestAppContext, opened: &OpenedAlbum) -> Option<f32> {
        cx.update_window(opened.window, |_, window, cx| window.render_frame(cx))
            .ok()?;
        let bar = cx.read(|cx| opened.shell.read(cx).player_bar().cloned())?;
        Some(cx.read(|cx| bar.read(cx).immersion.level()))
    }

    #[gpui::test]
    fn halfway_through_closing_the_backdrop_is_fading_out(cx: &mut TestAppContext) {
        let opened = playing(cx);
        assert!(opened.is_some(), "a track plays");
        let Some(opened) = opened else { return };
        assert!(expand(cx, &opened).is_some(), "the sheet opens");
        let open = backdrop_level(cx, &opened).unwrap_or_default();

        assert!(click(cx, opened.window, COLLAPSE_ID).is_some());
        wait(cx, SHEET_SLIDE / 2);
        let halfway = backdrop_level(cx, &opened).unwrap_or_default();

        assert!((open - 1.0).abs() < f32::EPSILON, "{open}");
        assert!(halfway > 0.0 && halfway < open, "{halfway}");
    }

    #[gpui::test]
    fn with_reduced_motion_the_sheet_closes_at_once(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let opened = playing(cx);
        assert!(opened.is_some(), "a track plays");
        let Some(opened) = opened else { return };
        assert!(expand(cx, &opened).is_some(), "the sheet opens");

        assert!(click(cx, opened.window, COLLAPSE_ID).is_some());

        assert_eq!(top_of(cx, opened.window, SHEET_ID), None);
        assert_eq!(backdrop_level(cx, &opened), Some(0.0));
    }

    #[gpui::test]
    fn without_a_cover_the_sheet_stays_opaque_over_opaque_chrome(cx: &mut TestAppContext) {
        let playing = start_first_track(cx);
        assert!(playing.is_some(), "a track plays");
        let Some((opened, _bar)) = playing else {
            return;
        };
        assert!(expand(cx, &opened).is_some(), "the sheet opens");

        assert_eq!(backdrop_level(cx, &opened), Some(0.0));
        assert_eq!(top_of(cx, opened.window, BACKDROP_ID), None);
    }
}
