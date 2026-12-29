use rune::TextStyle;

use super::render::STACK_GAPS;
use crate::theme::gpui_text_style;

const COLUMN_WIDTH: f32 = 400.0;
const COLUMN_PADDING_Y: f32 = 40.0;
const TIGHT_COLUMN_PADDING_Y: f32 = 20.0;
const TIGHT_GAPS: f32 = 0.7;
const USUAL_WIDTH: f32 = 1048.0;
const PLAYING_STACK_HEIGHT: f32 = 740.0;
const PANEL_WIDTH: f32 = 460.0;
const PANEL_SHARE: f32 = 2.0 / 3.0;
const MAX_PANEL_WIDENING: f32 = 1.75;
const MAX_LYRICS_WIDENING: f32 = 1.4;
const USUAL_GROWTH: f32 = 1.0;
const MAX_GROWTH: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::shell) struct SheetScale {
    growth: f32,
    panel_widening: f32,
    column_extra: f32,
    tightness: f32,
    device: f32,
}

impl SheetScale {
    pub(in crate::shell) fn for_area(width: f32, height: f32, device: f32) -> Self {
        let across = width / USUAL_WIDTH;
        let down = (height - 2.0 * COLUMN_PADDING_Y) / PLAYING_STACK_HEIGHT;
        let growth = across.min(down).clamp(USUAL_GROWTH, MAX_GROWTH);
        let left_over = (width - USUAL_WIDTH * growth).max(0.0);
        let widening = 1.0 + left_over * PANEL_SHARE / (PANEL_WIDTH * growth);
        let panel_widening = widening.min(MAX_PANEL_WIDENING);
        let beside = left_over - PANEL_WIDTH * growth * (panel_widening - 1.0);
        let padding_given = 2.0 * (COLUMN_PADDING_Y - TIGHT_COLUMN_PADDING_Y);
        let above_usual = height - 2.0 * COLUMN_PADDING_Y - PLAYING_STACK_HEIGHT;
        let gaps_given = STACK_GAPS * growth * (1.0 - TIGHT_GAPS);
        let given = padding_given + gaps_given;
        let wanted = given * (above_usual / padding_given).clamp(0.0, 1.0);
        let column_extra = wanted.min(beside);
        Self {
            growth,
            panel_widening,
            column_extra,
            tightness: column_extra / given,
            device,
        }
    }

    #[cfg(test)]
    pub(in crate::shell) const fn usual(device: f32) -> Self {
        Self {
            growth: USUAL_GROWTH,
            panel_widening: 1.0,
            column_extra: 0.0,
            tightness: 0.0,
            device,
        }
    }

    pub(in crate::shell) fn px(self, points: f32) -> f32 {
        (points * self.growth).round()
    }

    pub(in crate::shell) fn text(self, size: f32, weight: f32) -> TextStyle {
        gpui_text_style(self.px(size), weight, self.device)
    }

    pub(super) fn column_width(self) -> f32 {
        (COLUMN_WIDTH * self.growth + self.column_extra).round()
    }

    pub(super) fn column_padding(self) -> f32 {
        COLUMN_PADDING_Y - (COLUMN_PADDING_Y - TIGHT_COLUMN_PADDING_Y) * self.tightness
    }

    pub(super) fn gap(self, points: f32) -> f32 {
        self.px(points * (1.0 - (1.0 - TIGHT_GAPS) * self.tightness))
    }

    pub(in crate::shell) fn panel_width(self) -> f32 {
        self.px(PANEL_WIDTH * self.panel_widening)
    }

    pub(in crate::shell) fn lyrics_text(self, size: f32, weight: f32) -> TextStyle {
        self.text(size * self.panel_widening.min(MAX_LYRICS_WIDENING), weight)
    }

    pub(in crate::shell) const fn device(self) -> f32 {
        self.device
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEVICE: f32 = 2.0;
    const COVER: f32 = 400.0;

    #[test]
    fn small_and_usual_areas_keep_the_designed_sizes() {
        for (width, height) in [(0.0, 0.0), (728.0, 548.0), (1048.0, 748.0)] {
            assert_eq!(
                SheetScale::for_area(width, height, DEVICE),
                SheetScale::usual(DEVICE)
            );
        }
    }

    #[test]
    fn the_shorter_side_limits_the_growth() {
        let roomy = SheetScale::for_area(1835.0, 1028.0, DEVICE).px(COVER);

        assert!(roomy > COVER);
        assert_eq!(
            SheetScale::for_area(3440.0, 1028.0, DEVICE).px(COVER),
            roomy
        );
        assert_eq!(
            SheetScale::for_area(1048.0, 1600.0, DEVICE).px(COVER),
            COVER
        );
    }

    #[test]
    fn a_large_area_gives_the_playing_column_extra_width() {
        for (width, height) in [(1515.0, 848.0), (1835.0, 1028.0)] {
            let sheet = SheetScale::for_area(width, height, DEVICE);

            assert!(sheet.column_width() > sheet.px(COLUMN_WIDTH) * 1.1);
            assert!(sheet.column_padding() < COLUMN_PADDING_Y);
            assert!(sheet.gap(32.0) < sheet.px(32.0));
        }
    }

    #[test]
    fn the_playing_column_only_widens_with_room_on_both_sides() {
        for (width, height) in [(728.0, 548.0), (1048.0, 748.0), (1048.0, 1600.0)] {
            let sheet = SheetScale::for_area(width, height, DEVICE);

            assert_eq!(sheet.column_width(), sheet.px(COLUMN_WIDTH));
            assert_eq!(sheet.column_padding(), COLUMN_PADDING_Y);
            assert_eq!(sheet.gap(32.0), sheet.px(32.0));
        }
    }

    #[test]
    fn a_growing_window_never_makes_the_playing_column_jump() {
        let columns: Vec<f32> = (700_u16..1200)
            .map(|height| SheetScale::for_area(1835.0, f32::from(height), DEVICE).column_width())
            .collect();

        for pair in columns.windows(2) {
            let step = pair[1] - pair[0];
            assert!((0.0..=4.0).contains(&step), "{pair:?}");
        }
    }

    #[test]
    fn the_side_panel_takes_most_of_the_width_left_over() {
        let sheet = SheetScale::for_area(1515.0, 848.0, DEVICE);
        let left_over = 1515.0 - sheet.px(USUAL_WIDTH);
        let taken = sheet.panel_width() - sheet.px(PANEL_WIDTH);

        assert!(taken > left_over * 0.6, "{taken} of {left_over}");
        assert!(taken < left_over * 0.7, "{taken} of {left_over}");
    }

    #[test]
    fn the_usual_area_leaves_nothing_for_the_side_panel() {
        let sheet = SheetScale::for_area(USUAL_WIDTH, 748.0, DEVICE);

        assert_eq!(sheet.panel_width(), PANEL_WIDTH);
        assert_eq!(sheet.lyrics_text(26.0, 700.0), sheet.text(26.0, 700.0));
    }

    #[test]
    fn lyrics_grow_with_the_side_panel_up_to_a_limit() {
        let size = |width| {
            SheetScale::for_area(width, 748.0, DEVICE)
                .lyrics_text(26.0, 700.0)
                .size
        };

        assert!(size(1148.0) > size(USUAL_WIDTH));
        assert!(size(1348.0) > size(1148.0));
        assert_eq!(size(2400.0), size(3440.0));
    }

    #[test]
    fn the_side_panel_stops_growing_on_an_ultrawide_screen() {
        let sheet = SheetScale::for_area(5120.0, 1300.0, DEVICE);

        assert!(sheet.panel_width() <= sheet.px(PANEL_WIDTH) * MAX_PANEL_WIDENING + 1.0);
    }

    #[test]
    fn growth_stops_at_twice_the_designed_size() {
        let huge = SheetScale::for_area(7680.0, 4320.0, DEVICE);

        assert_eq!(huge.px(COVER), COVER * MAX_GROWTH);
    }
}
