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

    fn level(self, now: Instant, reduce_motion: bool) -> f32 {
        if reduce_motion {
            return self.target();
        }
        self.shown(now)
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
            root.border_color(Rgba {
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
        let reduce_motion = cx.reduce_motion();
        if !reduce_motion && hover.progress(now) < 1.0 {
            window.request_animation_frame();
        }
        (self.style)(root, hover.level(now, reduce_motion))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;

    use gpui_kit::test::{TestEventExt, TestWindowExt};
    use gpui_kit::{
        AnyWindowHandle, AppContext, Entity, Fill, Hsla, InteractiveElement, StyleRefinement,
        TestAppContext, div, point, px,
    };

    use super::*;
    use crate::app_shell::album_grid::{AlbumGrid, card_artist_id, card_id};
    use crate::app_shell::library::LibraryContent;
    use crate::app_shell::test_support::{
        FakeConnector, Redraws, bounds_of, open_shell, saved_server,
    };
    use crate::app_shell::{AppShell, Screen};

    const PARTIAL_FRACTION: u32 = 10;
    const EDGE_INSET: f32 = 1.0;
    const FULL_HOVER: f32 = 1.0;
    const RESTING_HOVER: f32 = 0.0;
    const CARD_ID: &str = "hover-card";
    const TINT: Rgba = Rgba {
        r: 0.2,
        g: 0.4,
        b: 0.6,
        a: 1.0,
    };
    const EDGE: Rgba = Rgba {
        r: 0.9,
        g: 0.9,
        b: 0.9,
        a: 0.5,
    };

    fn painted_card(shown: f32) -> StyleRefinement {
        let ease = HoverEase::card(CARD_ID, div().id(CARD_ID), TINT, EDGE);
        let mut card = (ease.style)(div().id(CARD_ID), shown);
        card.style().clone()
    }

    fn album_grid(shell: &Entity<AppShell>, cx: &TestAppContext) -> Option<Entity<AlbumGrid>> {
        cx.read(|cx| match &shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => Some(browser.grid.clone()),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }

    fn open_library(cx: &mut TestAppContext) -> Option<(AnyWindowHandle, Entity<AlbumGrid>)> {
        let server = saved_server().ok()?;
        let (window, shell) =
            open_shell(cx, Arc::new(FakeConnector::default()), Some(server)).ok()?;
        cx.run_until_parked();
        ease(cx);
        let grid = album_grid(&shell, cx)?;
        Some((window, grid))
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

    #[test]
    fn hovering_eases_in_over_the_ease_duration() {
        let start = Instant::now();
        let mut hover = Hover::default();
        hover.turn(true, start);
        let midway = hover.shown(start + HOVER_EASE / PARTIAL_FRACTION);

        assert!((hover.shown(start) - RESTING_HOVER).abs() < f32::EPSILON);
        assert!(midway > RESTING_HOVER && midway < FULL_HOVER, "{midway}");
        assert!((hover.shown(start + HOVER_EASE) - FULL_HOVER).abs() < f32::EPSILON);
    }

    #[test]
    fn leaving_midway_eases_back_from_where_it_was() {
        let start = Instant::now();
        let midway_at = start + HOVER_EASE / PARTIAL_FRACTION;
        let mut hover = Hover::default();
        hover.turn(true, start);
        let midway = hover.shown(midway_at);

        hover.turn(false, midway_at);

        assert!((hover.shown(midway_at) - midway).abs() < f32::EPSILON);
        assert!((hover.shown(midway_at + HOVER_EASE) - RESTING_HOVER).abs() < f32::EPSILON);
    }

    #[test]
    fn with_reduced_motion_the_level_jumps_to_its_target() {
        let start = Instant::now();
        let mut hover = Hover::default();
        hover.turn(true, start);

        assert!((hover.level(start, true) - FULL_HOVER).abs() < f32::EPSILON);
    }

    #[test]
    fn a_hovered_card_tints_its_background_and_border() {
        let resting = painted_card(RESTING_HOVER);
        let hovered = painted_card(FULL_HOVER);

        assert_eq!(
            hovered.background,
            Some(Fill::from(Rgba {
                a: CARD_HOVER_ALPHA,
                ..TINT
            }))
        );
        assert_eq!(hovered.border_color, Some(Hsla::from(EDGE)));
        assert_eq!(
            resting.background,
            Some(Fill::from(Rgba { a: 0.0, ..TINT }))
        );
        assert_eq!(
            resting.border_color,
            Some(Hsla::from(Rgba { a: 0.0, ..EDGE }))
        );
    }

    #[gpui::test]
    fn hovering_a_tile_keeps_its_text_in_place(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some((window, _grid)) = opened else {
            return;
        };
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
    fn hovering_a_tile_animates_only_while_it_eases(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some((window, grid)) = opened else { return };
        let redraws = Redraws::default().watch(&grid, cx);

        hover(cx, window, 0);
        let easing = redraws.in_a_second(cx, window);
        let settled = redraws.in_a_second(cx, window);
        hover(cx, window, 1);
        let leaving = redraws.in_a_second(cx, window);

        assert!(easing > 0, "hovering eases the tile in");
        assert_eq!(settled, 0, "{settled} redraws once the tile settles");
        assert!(leaving > 0, "leaving eases the tile back");
    }

    #[gpui::test]
    fn a_tile_hovered_at_its_bottom_edge_settles_without_oscillating(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some((window, grid)) = opened else { return };
        let card = bounds_of(cx, window, card_id(0));
        assert!(card.is_some(), "the first tile shows");
        let Some(card) = card else { return };
        let edge = point(card.center().x, card.bottom() - px(EDGE_INSET));
        let redraws = Redraws::default().watch(&grid, cx);

        let moved = cx.update_window(window, |_, window, cx| window.pointer_move(edge, None, cx));
        assert!(moved.is_ok(), "the window is open");
        redraws.in_a_second(cx, window);
        let settled = redraws.in_a_second(cx, window);

        assert_eq!(settled, 0, "{settled} redraws after the hover settles");
        assert_eq!(bounds_of(cx, window, card_id(0)), Some(card));
    }

    #[gpui::test]
    fn with_reduced_motion_hovering_a_tile_does_not_animate(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some((window, grid)) = opened else { return };
        let card = bounds_of(cx, window, card_id(0));
        assert!(card.is_some(), "the first tile shows");
        let redraws = Redraws::default().watch(&grid, cx);

        hover(cx, window, 0);
        let hovering = redraws.in_a_second(cx, window);

        assert_eq!(
            hovering, 0,
            "{hovering} animation redraws with reduced motion"
        );
        assert_eq!(bounds_of(cx, window, card_id(0)), card);
    }
}
