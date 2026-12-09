use std::time::{Duration, Instant};

use gpui_kit::{
    App, ElementId, IntoElement, RenderOnce, Rgba, StatefulInteractiveElement, Styled, Window,
    ease_out_quint,
};

pub(super) const HOVER_EASE: Duration = Duration::from_millis(180);
const CARD_HOVER_ALPHA: f32 = 0.09;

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
    style: Box<dyn FnOnce(E, f32) -> E>,
}

impl<E: StatefulInteractiveElement + IntoElement + 'static> HoverEase<E> {
    pub(super) fn new(
        id: impl Into<ElementId>,
        root: E,
        style: impl FnOnce(E, f32) -> E + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            root,
            style: Box::new(style),
        }
    }
}

impl<E: StatefulInteractiveElement + IntoElement + Styled + 'static> HoverEase<E> {
    pub(super) fn surface(id: impl Into<ElementId>, root: E, color: Rgba) -> Self {
        Self::new(id, root, move |root, shown| {
            root.bg(Rgba {
                a: color.a * shown,
                ..color
            })
        })
    }

    pub(super) fn card(id: impl Into<ElementId>, root: E, tint: Rgba, edge: Rgba) -> Self {
        Self::new(id, root, move |root, shown| {
            root.border_1()
                .border_color(Rgba {
                    a: edge.a * shown,
                    ..edge
                })
                .bg(Rgba {
                    a: CARD_HOVER_ALPHA * shown,
                    ..tint
                })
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
        let shown = if cx.reduce_motion() {
            hover.target()
        } else {
            if hover.progress(now) < 1.0 {
                window.request_animation_frame();
            }
            hover.shown(now)
        };
        #[cfg(test)]
        tests::record_hover(self.id, shown, cx);
        (self.style)(root, shown)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Arc;

    use gpui_kit as gpui;

    use gpui_kit::test::{TestEventExt, TestWindowExt};
    use gpui_kit::{AnyWindowHandle, App, AppContext, Global, TestAppContext, point, px};

    use super::*;
    use crate::app_shell::album_grid::{card_artist_id, card_id};
    use crate::app_shell::test_support::{FakeConnector, bounds_of, open_shell, saved_server};

    #[derive(Default)]
    struct RecordedHover(HashMap<ElementId, f32>);

    impl Global for RecordedHover {}

    pub(super) fn record_hover(id: ElementId, shown: f32, cx: &mut App) {
        if !cx.has_global::<RecordedHover>() {
            cx.set_global(RecordedHover::default());
        }
        cx.global_mut::<RecordedHover>().0.insert(id, shown);
    }

    fn shown_of(cx: &mut TestAppContext, window: AnyWindowHandle, id: impl Into<ElementId>) -> f32 {
        let rendered = cx.update_window(window, |_, window, cx| window.render_frame(cx));
        assert!(rendered.is_ok(), "the window is open");
        let id = id.into();
        cx.read(|cx| {
            cx.try_global::<RecordedHover>()
                .and_then(|recorded| recorded.0.get(&id).copied())
                .unwrap_or_default()
        })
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

    const PARTIAL_FRACTION: u32 = 10;
    const EDGE_INSET: f32 = 1.0;
    const SETTLE_ROUNDS: usize = 6;
    const FULL_HOVER: f32 = 1.0;
    const RESTING_HOVER: f32 = 0.0;

    #[gpui::test]
    fn hovering_a_tile_keeps_its_text_in_place(cx: &mut TestAppContext) {
        let window = open_library(cx);
        assert!(window.is_some(), "the library opens");
        let Some(window) = window else { return };
        let resting_card = bounds_of(cx, window, card_id(0));
        let resting_artist = bounds_of(cx, window, card_artist_id(0));
        assert!(resting_card.is_some(), "the first tile shows");
        assert!(resting_artist.is_some(), "the artist line shows");

        hover(cx, window, 0);

        assert_eq!(bounds_of(cx, window, card_id(0)), resting_card);
        assert_eq!(bounds_of(cx, window, card_artist_id(0)), resting_artist);

        ease(cx);

        assert_eq!(bounds_of(cx, window, card_id(0)), resting_card);
        assert_eq!(bounds_of(cx, window, card_artist_id(0)), resting_artist);
    }

    #[gpui::test]
    fn a_hovered_tile_eases_its_surface_and_settles_back(cx: &mut TestAppContext) {
        let window = open_library(cx);
        assert!(window.is_some(), "the library opens");
        let Some(window) = window else { return };
        assert!((shown_of(cx, window, card_id(0)) - RESTING_HOVER).abs() < f32::EPSILON);

        hover(cx, window, 0);

        assert!(
            shown_of(cx, window, card_id(0)) < FULL_HOVER,
            "the surface eases in instead of snapping"
        );

        cx.executor().advance_clock(HOVER_EASE / PARTIAL_FRACTION);
        cx.run_until_parked();
        let midway = shown_of(cx, window, card_id(0));
        assert!(
            midway > RESTING_HOVER && midway < FULL_HOVER,
            "{midway} is midway through easing in"
        );

        ease(cx);

        assert!((shown_of(cx, window, card_id(0)) - FULL_HOVER).abs() < f32::EPSILON);

        hover(cx, window, 1);

        assert!(
            shown_of(cx, window, card_id(0)) > RESTING_HOVER,
            "leaving eases back instead of snapping"
        );

        ease(cx);

        assert!((shown_of(cx, window, card_id(0)) - RESTING_HOVER).abs() < f32::EPSILON);
    }

    #[gpui::test]
    fn leaving_a_tile_midway_eases_back_from_where_it_was(cx: &mut TestAppContext) {
        let window = open_library(cx);
        assert!(window.is_some(), "the library opens");
        let Some(window) = window else { return };

        hover(cx, window, 0);
        cx.executor().advance_clock(HOVER_EASE / PARTIAL_FRACTION);
        cx.run_until_parked();
        let midway = shown_of(cx, window, card_id(0));
        hover(cx, window, 1);
        let leaving = shown_of(cx, window, card_id(0));

        assert!(midway > RESTING_HOVER && midway < FULL_HOVER);
        assert!((leaving - midway).abs() < f32::EPSILON);
    }

    #[gpui::test]
    fn a_tile_hovered_at_its_bottom_edge_settles_without_oscillating(cx: &mut TestAppContext) {
        let window = open_library(cx);
        assert!(window.is_some(), "the library opens");
        let Some(window) = window else { return };
        let card = bounds_of(cx, window, card_id(0));
        assert!(card.is_some(), "the first tile shows");
        let Some(card) = card else { return };
        let edge = point(card.center().x, card.bottom() - px(EDGE_INSET));

        let moved = cx.update_window(window, |_, window, cx| window.pointer_move(edge, None, cx));
        assert!(moved.is_ok(), "the window is open");
        let mut previous = RESTING_HOVER;
        for _ in 0..SETTLE_ROUNDS {
            ease(cx);
            let current = shown_of(cx, window, card_id(0));
            assert!(current >= previous, "{current} never drops back down");
            previous = current;
        }

        assert!((previous - FULL_HOVER).abs() < f32::EPSILON);
        assert_eq!(bounds_of(cx, window, card_id(0)), Some(card));
    }

    #[gpui::test]
    fn with_reduced_motion_a_hovered_tile_updates_at_once(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let window = open_library(cx);
        assert!(window.is_some(), "the library opens");
        let Some(window) = window else { return };
        let card = bounds_of(cx, window, card_id(0));
        assert!(card.is_some(), "the first tile shows");

        hover(cx, window, 0);

        assert!((shown_of(cx, window, card_id(0)) - FULL_HOVER).abs() < f32::EPSILON);

        hover(cx, window, 1);

        assert!((shown_of(cx, window, card_id(0)) - RESTING_HOVER).abs() < f32::EPSILON);
        assert_eq!(bounds_of(cx, window, card_id(0)), card);
    }
}
