use gpui_kit::{
    AnyElement, Context, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels,
    ScrollHandle, StatefulInteractiveElement, Styled, TestSupportExt, div, point, px, svg,
};

use super::HomePage;
use super::shelves::HomeRow;
use crate::app_shell::hover_ease::HoverEase;
use crate::assets::IconName;
use crate::theme::palette;

const PREVIOUS_ID: &str = "home-row-previous";
const NEXT_ID: &str = "home-row-next";
const ARROW_SIZE: f32 = 28.0;
const ARROW_ICON_SIZE: f32 = 16.0;
const ARROW_GAP: f32 = 4.0;
const DISABLED_OPACITY: f32 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    Previous,
    Next,
}

impl Direction {
    const fn icon(self) -> IconName {
        match self {
            Self::Previous => IconName::ChevronLeft,
            Self::Next => IconName::ChevronRight,
        }
    }

    pub(super) fn arrow_id(self, row: HomeRow) -> ElementId {
        let prefix = match self {
            Self::Previous => PREVIOUS_ID,
            Self::Next => NEXT_ID,
        };
        ElementId::from((prefix, row as usize))
    }
}

fn paged_offset(direction: Direction, offset: Pixels, max: Pixels, page: Pixels) -> Pixels {
    match direction {
        Direction::Previous => (offset + page).min(Pixels::ZERO),
        Direction::Next => (offset - page).max(-max),
    }
}

fn can_page(direction: Direction, offset: Pixels, max: Pixels) -> bool {
    let offset = f32::from(offset);
    match direction {
        Direction::Previous => offset < 0.0,
        Direction::Next => offset > -f32::from(max),
    }
}

fn page(scroll: &ScrollHandle, direction: Direction) {
    let offset = scroll.offset();
    let paged = paged_offset(
        direction,
        offset.x,
        scroll.max_offset().x,
        scroll.bounds().size.width,
    );
    scroll.set_offset(point(paged, offset.y));
}

pub(super) fn render_row_arrows(
    row: HomeRow,
    scroll: &ScrollHandle,
    cx: &mut Context<HomePage>,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(ARROW_GAP))
        .child(render_arrow(row, Direction::Previous, scroll, cx))
        .child(render_arrow(row, Direction::Next, scroll, cx))
}

fn render_arrow(
    row: HomeRow,
    direction: Direction,
    scroll: &ScrollHandle,
    cx: &mut Context<HomePage>,
) -> AnyElement {
    let id = direction.arrow_id(row);
    let enabled = can_page(direction, scroll.offset().x, scroll.max_offset().x);
    let arrow = div()
        .id(id.clone())
        .test_support()
        .size(px(ARROW_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .child(
            svg()
                .path(direction.icon().path())
                .size(px(ARROW_ICON_SIZE))
                .text_color(palette(cx).text),
        );
    if !enabled {
        return arrow.opacity(DISABLED_OPACITY).into_any_element();
    }
    let scroll = scroll.clone();
    let arrow = arrow
        .cursor_pointer()
        .on_click(cx.listener(move |_, _, _, cx| {
            page(&scroll, direction);
            cx.notify();
        }));
    HoverEase::surface(id, arrow, palette(cx).hover_background).into_any_element()
}

#[cfg(test)]
mod tests {
    use gpui_kit::px;

    use super::{Direction, can_page, paged_offset};

    const MAX: f32 = 1000.0;
    const PAGE: f32 = 400.0;
    const NEAR_END: f32 = -900.0;
    const NEAR_START: f32 = -100.0;

    #[test]
    fn next_moves_one_page_and_stops_at_the_end() {
        assert_eq!(
            paged_offset(Direction::Next, px(0.0), px(MAX), px(PAGE)),
            px(-PAGE)
        );
        assert_eq!(
            paged_offset(Direction::Next, px(NEAR_END), px(MAX), px(PAGE)),
            px(-MAX)
        );
    }

    #[test]
    fn previous_moves_one_page_back_and_stops_at_the_start() {
        assert_eq!(
            paged_offset(Direction::Previous, px(-MAX), px(MAX), px(PAGE)),
            px(PAGE - MAX)
        );
        assert_eq!(
            paged_offset(Direction::Previous, px(NEAR_START), px(MAX), px(PAGE)),
            px(0.0)
        );
    }

    #[test]
    fn each_arrow_switches_off_at_its_own_end() {
        assert!(!can_page(Direction::Previous, px(0.0), px(MAX)));
        assert!(can_page(Direction::Next, px(0.0), px(MAX)));
        assert!(can_page(Direction::Previous, px(-MAX), px(MAX)));
        assert!(!can_page(Direction::Next, px(-MAX), px(MAX)));
        assert!(!can_page(Direction::Next, px(0.0), px(0.0)));
    }
}
