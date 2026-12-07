use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt, AnyElement, Context, ElementId, InteractiveElement, IntoElement,
    ParentElement, Styled, TestSupportExt, div, ease_out_quint, px,
};

use super::AppShell;

pub(super) const PAGE_ID: &str = "page";
pub(super) const PAGE_ENTRANCE: Duration = Duration::from_millis(260);
const PAGE_RISE: f32 = 10.0;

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
        if cx.reduce_motion() {
            return page.into_any_element();
        }
        page.with_animation(
            key,
            Animation::new(PAGE_ENTRANCE).with_easing(ease_out_quint()),
            |page, progress| page.top(px(PAGE_RISE * (1.0 - progress))).opacity(progress),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;

    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, Pixels, TestAppContext};

    use super::*;
    use crate::app_shell::album_grid::card_id;
    use crate::app_shell::test_support::{FakeConnector, click, open_shell, saved_server};

    fn page_top(cx: &mut TestAppContext, window: AnyWindowHandle) -> Option<Pixels> {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(PAGE_ID).map(|page| page.bounds().top())
        })
        .ok()
        .flatten()
    }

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
        let settled = page_top(cx, window);

        assert!(click(cx, window, card_id(0)).is_some());
        let entering = page_top(cx, window);
        settle(cx);

        assert!(entering > settled, "{entering:?} starts below {settled:?}");
        assert_eq!(page_top(cx, window), settled);
    }

    #[gpui::test]
    fn refreshing_the_current_page_does_not_replay_its_entrance(cx: &mut TestAppContext) {
        let window = open_library(cx);
        assert!(window.is_some(), "the library opens");
        let Some(window) = window else { return };
        let settled = page_top(cx, window);

        let pressed = cx.update_window(window, |_, window, cx| window.press("f5", cx));
        cx.run_until_parked();

        assert!(pressed.is_ok());
        assert_eq!(page_top(cx, window), settled);
    }

    #[gpui::test]
    fn with_reduced_motion_pages_appear_in_place(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let window = open_library(cx);
        assert!(window.is_some(), "the library opens");
        let Some(window) = window else { return };
        let settled = page_top(cx, window);

        assert!(click(cx, window, card_id(0)).is_some());

        assert!(settled.is_some());
        assert_eq!(page_top(cx, window), settled);
    }
}
