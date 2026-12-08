use std::time::Duration;

use gpui_kit::{
    AnyElement, Context, ElementId, InteractiveElement, ParentElement, Styled, TestSupportExt, div,
};

use super::AppShell;
use super::entrance::{Rise, entrance};

pub(super) const PAGE_ID: &str = "page";
pub(super) const PAGE_ENTRANCE: Duration = Duration::from_millis(260);
const PAGE_RISE: Rise = Rise {
    duration: PAGE_ENTRANCE,
    distance: 10.0,
};

impl AppShell {
    pub(super) fn render_page_transition(
        key: ElementId,
        page: AnyElement,
        cx: &Context<Self>,
    ) -> AnyElement {
        let page = div()
            .id(PAGE_ID)
            .test_support()
            .relative()
            .size_full()
            .child(page);
        entrance(key, page, PAGE_RISE, Styled::top, cx)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;

    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, TestAppContext};

    use super::*;
    use crate::app_shell::album_grid::card_id;
    use crate::app_shell::test_support::{FakeConnector, click, open_shell, saved_server, top_of};

    fn settle(cx: &mut TestAppContext) {
        cx.executor().advance_clock(PAGE_ENTRANCE);
        cx.run_until_parked();
    }

    fn open_library(cx: &mut TestAppContext) -> Option<AnyWindowHandle> {
        let server = saved_server().ok()?;
        let (window, _shell) =
            open_shell(cx, Arc::new(FakeConnector::default()), Some(server)).ok()?;
        cx.run_until_parked();
        settle(cx);
        Some(window)
    }

    #[gpui::test]
    fn opening_another_page_rises_into_place(cx: &mut TestAppContext) {
        let window = open_library(cx);
        assert!(window.is_some(), "the library opens");
        let Some(window) = window else { return };
        let settled = top_of(cx, window, PAGE_ID);

        assert!(click(cx, window, card_id(0)).is_some());
        let entering = top_of(cx, window, PAGE_ID);
        settle(cx);

        assert!(entering > settled, "{entering:?} starts below {settled:?}");
        assert_eq!(top_of(cx, window, PAGE_ID), settled);
    }

    #[gpui::test]
    fn refreshing_the_current_page_does_not_replay_its_entrance(cx: &mut TestAppContext) {
        let window = open_library(cx);
        assert!(window.is_some(), "the library opens");
        let Some(window) = window else { return };
        let settled = top_of(cx, window, PAGE_ID);

        let pressed = cx.update_window(window, |_, window, cx| window.press("f5", cx));
        cx.run_until_parked();

        assert!(pressed.is_ok());
        assert_eq!(top_of(cx, window, PAGE_ID), settled);
    }

    #[gpui::test]
    fn with_reduced_motion_pages_appear_in_place(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let window = open_library(cx);
        assert!(window.is_some(), "the library opens");
        let Some(window) = window else { return };
        let settled = top_of(cx, window, PAGE_ID);

        assert!(click(cx, window, card_id(0)).is_some());

        assert!(settled.is_some());
        assert_eq!(top_of(cx, window, PAGE_ID), settled);
    }
}
