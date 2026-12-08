use std::time::{Duration, Instant};

use gpui_kit::{
    App, ElementId, IntoElement, RenderOnce, StatefulInteractiveElement, Styled, Window,
    ease_out_quint, px,
};

pub(super) const HOVER_EASE: Duration = Duration::from_millis(180);
pub(super) const HOVER_LIFT: f32 = 4.0;

#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Hover {
    hovered: bool,
    from: f32,
    since: Option<Instant>,
}

impl Hover {
    fn target(self) -> f32 {
        if self.hovered { 1.0 } else { 0.0 }
    }

    fn progress(self, now: Instant) -> f32 {
        self.since.map_or(1.0, |since| {
            let elapsed = now.saturating_duration_since(since);
            (elapsed.as_secs_f32() / HOVER_EASE.as_secs_f32()).min(1.0)
        })
    }

    fn shown(self, now: Instant) -> f32 {
        let eased = ease_out_quint()(self.progress(now));
        self.from + (self.target() - self.from) * eased
    }

    fn turn(&mut self, hovered: bool, now: Instant) {
        self.from = self.shown(now);
        self.hovered = hovered;
        self.since = Some(now);
    }
}

#[derive(IntoElement)]
pub(super) struct HoverEase<E: StatefulInteractiveElement + IntoElement + 'static> {
    id: ElementId,
    root: E,
    style: Box<dyn Fn(E, f32) -> E>,
}

impl<E: StatefulInteractiveElement + IntoElement + 'static> HoverEase<E> {
    pub(super) fn new(
        id: impl Into<ElementId>,
        root: E,
        style: impl Fn(E, f32) -> E + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            root,
            style: Box::new(style),
        }
    }
}

impl<E: StatefulInteractiveElement + IntoElement + Styled + 'static> HoverEase<E> {
    pub(super) fn lift(id: impl Into<ElementId>, root: E) -> Self {
        Self::new(id, root, |root, lift| {
            let rise = px(HOVER_LIFT * lift);
            root.relative().top(-rise).pb(rise).mb(-rise)
        })
    }
}

impl<E: StatefulInteractiveElement + IntoElement + 'static> RenderOnce for HoverEase<E> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| Hover::default());
        let hover = *state.read(cx);
        let now = cx.background_executor().now();
        let root = self.root.on_hover(move |hovered, _, cx| {
            let now = cx.background_executor().now();
            state.update(cx, |hover, cx| {
                if hover.hovered == *hovered {
                    return;
                }
                hover.turn(*hovered, now);
                cx.notify();
            });
        });
        if cx.reduce_motion() {
            return (self.style)(root, hover.target());
        }
        if hover.progress(now) < 1.0 {
            window.request_animation_frame();
        }
        (self.style)(root, hover.shown(now))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;

    use gpui_kit::test::{TestEventExt, TestWindowExt};
    use gpui_kit::{AnyWindowHandle, AppContext, Bounds, Pixels, TestAppContext, point};

    use super::*;
    use crate::app_shell::album_grid::card_id;
    use crate::app_shell::test_support::{FakeConnector, open_shell, saved_server};

    fn card_top(cx: &mut TestAppContext, window: AnyWindowHandle) -> Option<Pixels> {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(card_id(0)).map(|card| card.bounds().top())
        })
        .ok()
        .flatten()
    }

    fn hover(cx: &mut TestAppContext, window: AnyWindowHandle, position: usize) {
        let hovered = cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.hover(card_id(position), cx);
        });
        assert!(hovered.is_ok(), "the window is open");
        cx.run_until_parked();
    }

    fn ease(cx: &mut TestAppContext) {
        cx.executor().advance_clock(HOVER_EASE);
        cx.run_until_parked();
    }

    fn open_library(cx: &mut TestAppContext) -> Option<AnyWindowHandle> {
        let server = saved_server().ok()?;
        let (window, _shell) =
            open_shell(cx, Arc::new(FakeConnector::default()), Some(server)).ok()?;
        cx.run_until_parked();
        ease(cx);
        Some(window)
    }

    #[gpui::test]
    fn a_hovered_album_tile_eases_up_and_back_down(cx: &mut TestAppContext) {
        let window = open_library(cx);
        assert!(window.is_some(), "the library opens");
        let Some(window) = window else { return };
        let resting = card_top(cx, window).unwrap_or_default();
        let lifted = resting - px(HOVER_LIFT);

        hover(cx, window, 0);
        let rising = card_top(cx, window).unwrap_or_default();
        ease(cx);
        let raised = card_top(cx, window);
        hover(cx, window, 1);
        ease(cx);

        assert!(rising > lifted, "{rising:?} eases instead of snapping");
        assert_eq!(raised, Some(lifted));
        assert_eq!(card_top(cx, window), Some(resting));
    }

    #[gpui::test]
    fn with_reduced_motion_a_hovered_tile_lifts_at_once(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let window = open_library(cx);
        assert!(window.is_some(), "the library opens");
        let Some(window) = window else { return };
        let resting = card_top(cx, window).unwrap_or_default();

        hover(cx, window, 0);

        assert_eq!(card_top(cx, window), Some(resting - px(HOVER_LIFT)));
    }

    const EDGE_INSET: f32 = 1.0;
    const SETTLE_ROUNDS: usize = 6;
    const EARLY_FRACTION: u32 = 10;

    fn card_bounds(cx: &mut TestAppContext, window: AnyWindowHandle) -> Option<Bounds<Pixels>> {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(card_id(0)).map(|card| card.bounds())
        })
        .ok()
        .flatten()
    }

    #[gpui::test]
    fn a_tile_hovered_at_its_bottom_edge_rises_and_stays_up(cx: &mut TestAppContext) {
        let window = open_library(cx);
        assert!(window.is_some(), "the library opens");
        let Some(window) = window else { return };
        let card = card_bounds(cx, window);
        assert!(card.is_some(), "the first tile shows");
        let Some(card) = card else { return };
        let edge = point(card.center().x, card.bottom() - px(EDGE_INSET));

        let moved = cx.update_window(window, |_, window, cx| window.pointer_move(edge, None, cx));
        assert!(moved.is_ok(), "the window is open");
        for _ in 0..SETTLE_ROUNDS {
            ease(cx);
            assert!(card_bounds(cx, window).is_some());
        }

        assert_eq!(card_top(cx, window), Some(card.top() - px(HOVER_LIFT)));
    }

    #[gpui::test]
    fn leaving_a_tile_midway_eases_back_from_where_it_was(cx: &mut TestAppContext) {
        let window = open_library(cx);
        assert!(window.is_some(), "the library opens");
        let Some(window) = window else { return };
        let resting = card_top(cx, window).unwrap_or_default();

        hover(cx, window, 0);
        cx.executor().advance_clock(HOVER_EASE / EARLY_FRACTION);
        cx.run_until_parked();
        let midway = card_top(cx, window).unwrap_or_default();
        hover(cx, window, 1);
        let leaving = card_top(cx, window).unwrap_or_default();

        assert!(midway < resting, "{midway:?} has started to rise");
        assert!(
            midway > resting - px(HOVER_LIFT),
            "{midway:?} is still rising"
        );
        assert_eq!(leaving, midway);
    }
}
