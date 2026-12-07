use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt, App, ElementId, IntoElement, RenderOnce, StatefulInteractiveElement,
    Styled, Window, ease_out_quint, px,
};

pub(super) const HOVER_EASE: Duration = Duration::from_millis(180);
pub(super) const HOVER_LIFT: f32 = 4.0;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Hover {
    pub(super) hovered: bool,
    changes: usize,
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
            root.relative().top(px(-HOVER_LIFT * lift))
        })
    }
}

impl<E: StatefulInteractiveElement + IntoElement + 'static> RenderOnce for HoverEase<E> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| Hover::default());
        let hover = *state.read(cx);
        let root = self.root.on_hover(move |hovered, _, cx| {
            state.update(cx, |hover, cx| {
                if hover.hovered == *hovered {
                    return;
                }
                hover.hovered = *hovered;
                hover.changes += 1;
                cx.notify();
            });
        });
        let settled = if hover.hovered { 1.0 } else { 0.0 };
        if hover.changes == 0 || cx.reduce_motion() {
            return (self.style)(root, settled).into_any_element();
        }
        let style = self.style;
        let entering = hover.hovered;
        root.with_animation(
            ElementId::NamedChild(Arc::new(self.id), hover.changes.to_string().into()),
            Animation::new(HOVER_EASE).with_easing(ease_out_quint()),
            move |root, progress| style(root, if entering { progress } else { 1.0 - progress }),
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
}
