use rune::{Cursor, Cx, El, Spring, Tx, el, icon, row};

use super::shelves::HomeRow;
use crate::ActiveTheme;
use crate::shell::Shell;
use crate::visual::button_press;
use crate::visual::hover_surface;
use crate::visual::outline_hovered;
use crate::{IconName, Palette};

pub(super) const PREVIOUS_ID: &str = "home-row-previous";
pub(super) const NEXT_ID: &str = "home-row-next";
const PREVIOUS_LABEL: &str = "Previous page";
const NEXT_LABEL: &str = "Next page";
const ARROW_SIZE: f32 = 28.0;
const ARROW_RADIUS: f32 = ARROW_SIZE / 2.0;
const ARROW_ICON_SIZE: f32 = 16.0;
const ARROW_GAP: f32 = 4.0;
const SHOWN: f32 = 1.0;
const DISABLED_OPACITY: f32 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    Previous,
    Next,
}

impl Direction {
    const ALL: [Self; 2] = [Self::Previous, Self::Next];

    const fn glyph(self) -> IconName {
        match self {
            Self::Previous => IconName::ChevronLeft,
            Self::Next => IconName::ChevronRight,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Previous => PREVIOUS_LABEL,
            Self::Next => NEXT_LABEL,
        }
    }

    const fn prefix(self) -> &'static str {
        match self {
            Self::Previous => PREVIOUS_ID,
            Self::Next => NEXT_ID,
        }
    }

    pub(super) fn key(self, home_row: HomeRow) -> String {
        format!("{}-{}", self.prefix(), home_row.index())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct RowMetrics {
    pub(super) offset: f32,
    pub(super) max: f32,
    pub(super) width: f32,
}

pub(super) fn paged_offset(direction: Direction, metrics: RowMetrics) -> f32 {
    match direction {
        Direction::Previous => (metrics.offset - metrics.width).max(0.0),
        Direction::Next => (metrics.offset + metrics.width).min(metrics.max),
    }
}

pub(super) fn can_page(direction: Direction, metrics: RowMetrics) -> bool {
    match direction {
        Direction::Previous => metrics.offset > 0.0,
        Direction::Next => metrics.offset < metrics.max,
    }
}

pub(super) fn page_row(
    direction: Direction,
    home_row: HomeRow,
    metrics: &mut RowMetrics,
    tx: &mut Tx,
) {
    if !can_page(direction, *metrics) {
        return;
    }
    let next = paged_offset(direction, *metrics);
    metrics.offset = next;
    tx.scroll_to_instant(home_row.row_id(), next, 0.0);
}

pub(super) fn render_row_arrows(
    home_row: HomeRow,
    metrics: RowMetrics,
    theme: &ActiveTheme,
    cx: &Cx<Shell>,
) -> El {
    row().items_center().gap(ARROW_GAP).children(
        Direction::ALL
            .map(|direction| render_arrow(direction, home_row, metrics, &theme.palette, cx)),
    )
}

fn render_arrow(
    direction: Direction,
    home_row: HomeRow,
    metrics: RowMetrics,
    palette: &Palette,
    cx: &Cx<Shell>,
) -> El {
    let arrow = arrow_button(direction, home_row, metrics, palette);
    if !can_page(direction, metrics) {
        return arrow;
    }
    hover_surface(
        outline_hovered(arrow, palette),
        palette.hover_background,
        cx,
    )
}

fn arrow_button(
    direction: Direction,
    home_row: HomeRow,
    metrics: RowMetrics,
    palette: &Palette,
) -> El {
    let can_page = can_page(direction, metrics);
    let (palette, opacity) = if can_page {
        (*palette, SHOWN)
    } else {
        palette.unavailable(DISABLED_OPACITY)
    };
    let button = el()
        .key(direction.key(home_row))
        .size(ARROW_SIZE, ARROW_SIZE)
        .center()
        .radius(ARROW_RADIUS)
        .motion(Spring::NONE)
        .focusable(false)
        .role("button")
        .label(direction.label())
        .help(direction.label())
        .child(icon(direction.glyph().icon(), ARROW_ICON_SIZE).color(palette.text.into()));
    if !can_page {
        return button.opacity(opacity);
    }
    button_press(button)
        .cursor(Cursor::Pointer)
        .on_press(move |shell: &mut Shell, tx: &mut Tx| {
            shell.page_home_row(home_row, direction, tx);
        })
}

#[cfg(test)]
mod tests {
    use super::{Direction, RowMetrics, can_page, paged_offset};

    const MAX: f32 = 1000.0;
    const PAGE: f32 = 400.0;
    const NEAR_END: f32 = 900.0;
    const NEAR_START: f32 = 100.0;

    const fn metrics(offset: f32) -> RowMetrics {
        RowMetrics {
            offset,
            max: MAX,
            width: PAGE,
        }
    }

    #[test]
    fn next_moves_one_page_and_stops_at_the_end() {
        assert_eq!(paged_offset(Direction::Next, metrics(0.0)), PAGE);
        assert_eq!(paged_offset(Direction::Next, metrics(NEAR_END)), MAX);
    }

    #[test]
    fn previous_moves_one_page_back_and_stops_at_the_start() {
        assert_eq!(paged_offset(Direction::Previous, metrics(MAX)), MAX - PAGE);
        assert_eq!(paged_offset(Direction::Previous, metrics(NEAR_START)), 0.0);
    }

    #[test]
    fn each_arrow_switches_off_at_its_own_end() {
        assert!(!can_page(Direction::Previous, metrics(0.0)));
        assert!(can_page(Direction::Next, metrics(0.0)));
        assert!(can_page(Direction::Previous, metrics(MAX)));
        assert!(!can_page(Direction::Next, metrics(MAX)));
        let empty = RowMetrics {
            offset: 0.0,
            max: 0.0,
            width: PAGE,
        };
        assert!(!can_page(Direction::Next, empty));
    }
}
