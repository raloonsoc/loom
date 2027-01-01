use loom_domain::PanelShare;
use rune::TextStyle;

use super::render::STACK_GAPS;
use crate::theme::{gpui_scaled_text_style, gpui_text_style};

const COLUMN_WIDTH: f32 = 400.0;
const COLUMN_PADDING_Y: f32 = 40.0;
const TIGHT_COLUMN_PADDING_Y: f32 = 20.0;
const TIGHT_GAPS: f32 = 0.7;
const USUAL_WIDTH: f32 = 1048.0;
const PLAYING_STACK_HEIGHT: f32 = 740.0;
const PANEL_WIDTH: f32 = 460.0;
const PANEL_SHARE: f32 = 2.0 / 3.0;
const MAX_PANEL_WIDENING: f32 = 1.75;
const MIN_PANEL_WIDTH: f32 = 320.0;
const MIN_COLUMN_AREA: f32 = 448.0;
const MIN_LYRICS_WIDENING: f32 = 0.8;
const MAX_LYRICS_WIDENING: f32 = 1.4;
const USUAL_HEIGHT: f32 = 748.0;
const TIGHTENING_HEIGHT: f32 = 30.0;
const BESIDE_COVER_HEIGHT: f32 = USUAL_HEIGHT - COLUMN_WIDTH;
const COLUMN_MARGIN: f32 = 24.0;
const MIN_COLUMN_WIDTH: f32 = 300.0;
const USUAL_GROWTH: f32 = 1.0;
const MAX_GROWTH: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::shell) struct SheetScale {
    growth: f32,
    panel_width: f32,
    column_width: f32,
    tightness: f32,
    device: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PanelLimits {
    area: f32,
    narrowest: f32,
    widest: f32,
}

impl PanelLimits {
    pub(super) fn for_area(width: f32, height: f32) -> Self {
        let growth = growth(width, height);
        let automatic = automatic_panel_width(width, growth);
        let column = (MIN_COLUMN_AREA * growth).min(width - automatic);
        Self {
            area: width,
            narrowest: MIN_PANEL_WIDTH * growth,
            widest: width - column,
        }
    }

    pub(super) fn share(self, panel_width: f32) -> Option<PanelShare> {
        PanelShare::try_from(self.within(panel_width) / self.area).ok()
    }

    fn width(self, share: PanelShare) -> f32 {
        self.within(share.fraction() * self.area)
    }

    fn within(self, panel_width: f32) -> f32 {
        panel_width.min(self.widest).max(self.narrowest)
    }
}

fn growth(width: f32, height: f32) -> f32 {
    let across = width / USUAL_WIDTH;
    let down = (height - 2.0 * COLUMN_PADDING_Y) / PLAYING_STACK_HEIGHT;
    across.min(down).clamp(USUAL_GROWTH, MAX_GROWTH)
}

fn automatic_panel_width(width: f32, growth: f32) -> f32 {
    let left_over = (width - USUAL_WIDTH * growth).max(0.0);
    let usual = PANEL_WIDTH * growth;
    let beside_column = width - MIN_COLUMN_WIDTH - 2.0 * COLUMN_MARGIN;
    if beside_column < usual {
        return beside_column.clamp(MIN_PANEL_WIDTH, usual);
    }
    (usual + left_over * PANEL_SHARE).min(usual * MAX_PANEL_WIDENING)
}

impl SheetScale {
    pub(in crate::shell) fn for_area(
        width: f32,
        height: f32,
        chosen: Option<PanelShare>,
        device: f32,
    ) -> Self {
        let growth = growth(width, height);
        let panel_width = chosen.map_or_else(
            || automatic_panel_width(width, growth),
            |share| PanelLimits::for_area(width, height).width(share),
        );
        let usual_column_area = (USUAL_WIDTH - PANEL_WIDTH) * growth;
        let beside = (width - panel_width - usual_column_area).max(0.0);
        let above_usual = height - 2.0 * COLUMN_PADDING_Y - PLAYING_STACK_HEIGHT;
        let spare_height =
            (height - 2.0 * COLUMN_PADDING_Y - PLAYING_STACK_HEIGHT * growth).max(0.0);
        let padding_given = 2.0 * (COLUMN_PADDING_Y - TIGHT_COLUMN_PADDING_Y);
        let gaps_given = STACK_GAPS * growth * (1.0 - TIGHT_GAPS);
        let given = padding_given + gaps_given;
        let tightening = given * (above_usual / padding_given).clamp(0.0, 1.0);
        let column_extra = beside.min(spare_height + tightening);
        let across = width - panel_width - 2.0 * COLUMN_MARGIN;
        let down = if height < USUAL_HEIGHT {
            height - BESIDE_COVER_HEIGHT
        } else {
            f32::INFINITY
        };
        let room = across.min(down).max(MIN_COLUMN_WIDTH);
        let widened = (column_extra - spare_height).max(0.0) / given;
        let shortened = ((USUAL_HEIGHT - height) / TIGHTENING_HEIGHT).clamp(0.0, 1.0);
        Self {
            growth,
            panel_width,
            column_width: (COLUMN_WIDTH * growth + column_extra).min(room),
            tightness: widened.max(shortened),
            device,
        }
    }

    #[cfg(test)]
    pub(in crate::shell) const fn usual(device: f32) -> Self {
        Self {
            growth: USUAL_GROWTH,
            panel_width: PANEL_WIDTH,
            column_width: COLUMN_WIDTH,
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
        self.column_width.round()
    }

    pub(super) fn column_padding(self) -> f32 {
        COLUMN_PADDING_Y - (COLUMN_PADDING_Y - TIGHT_COLUMN_PADDING_Y) * self.tightness
    }

    pub(super) fn gap(self, points: f32) -> f32 {
        self.px(points * (1.0 - (1.0 - TIGHT_GAPS) * self.tightness))
    }

    pub(in crate::shell) fn panel_width(self) -> f32 {
        self.panel_width.round()
    }

    pub(in crate::shell) fn lyrics_text(self, size: f32, weight: f32, line: f32) -> TextStyle {
        let widening = self.panel_width / (PANEL_WIDTH * self.growth);
        let widening = widening.clamp(MIN_LYRICS_WIDENING, MAX_LYRICS_WIDENING);
        gpui_scaled_text_style(self.px(size * widening), weight, line, self.device)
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
    const LINE: f32 = 1.2;

    #[test]
    fn the_usual_area_keeps_the_designed_sizes() {
        assert_eq!(
            SheetScale::for_area(USUAL_WIDTH, USUAL_HEIGHT, None, DEVICE),
            SheetScale::usual(DEVICE)
        );
    }

    #[test]
    fn a_short_area_makes_the_playing_column_smaller() {
        let column = |height| {
            let sheet = SheetScale::for_area(USUAL_WIDTH, height, None, DEVICE);
            (sheet.column_width(), sheet.column_padding())
        };

        assert_eq!(column(USUAL_HEIGHT), (COLUMN_WIDTH, COLUMN_PADDING_Y));
        assert_eq!(column(700.0), (352.0, TIGHT_COLUMN_PADDING_Y));
        assert_eq!(column(400.0), (MIN_COLUMN_WIDTH, TIGHT_COLUMN_PADDING_Y));
    }

    #[test]
    fn a_narrow_area_leaves_room_for_the_playing_column() {
        let sheet = SheetScale::for_area(700.0, USUAL_HEIGHT, None, DEVICE);

        assert_eq!(sheet.column_width(), MIN_COLUMN_WIDTH);
        assert_eq!(sheet.panel_width(), 352.0);
    }

    #[test]
    fn the_shorter_side_limits_the_growth() {
        let roomy = SheetScale::for_area(1835.0, 1028.0, None, DEVICE).px(COVER);

        assert!(roomy > COVER);
        assert_eq!(
            SheetScale::for_area(3440.0, 1028.0, None, DEVICE).px(COVER),
            roomy
        );
        assert_eq!(
            SheetScale::for_area(1048.0, 1600.0, None, DEVICE).px(COVER),
            COVER
        );
    }

    #[test]
    fn a_large_area_gives_the_playing_column_extra_width() {
        for (width, height) in [(1515.0, 848.0), (1835.0, 1028.0)] {
            let sheet = SheetScale::for_area(width, height, None, DEVICE);

            assert!(sheet.column_width() > sheet.px(COLUMN_WIDTH) * 1.1);
            assert!(sheet.column_padding() < COLUMN_PADDING_Y);
            assert!(sheet.gap(32.0) < sheet.px(32.0));
        }
    }

    #[test]
    fn the_playing_column_only_widens_with_room_on_both_sides() {
        for (width, height) in [(1048.0, 748.0), (1048.0, 1600.0)] {
            let sheet = SheetScale::for_area(width, height, None, DEVICE);

            assert_eq!(sheet.column_width(), sheet.px(COLUMN_WIDTH));
            assert_eq!(sheet.column_padding(), COLUMN_PADDING_Y);
            assert_eq!(sheet.gap(32.0), sheet.px(32.0));
        }
    }

    #[test]
    fn a_growing_window_never_makes_the_playing_column_jump() {
        let columns: Vec<f32> = (700_u16..1200)
            .map(|height| {
                SheetScale::for_area(1835.0, f32::from(height), None, DEVICE).column_width()
            })
            .collect();

        for pair in columns.windows(2) {
            let step = pair[1] - pair[0];
            assert!((0.0..=4.0).contains(&step), "{pair:?}");
        }
    }

    #[test]
    fn the_side_panel_takes_most_of_the_width_left_over() {
        let sheet = SheetScale::for_area(1515.0, 848.0, None, DEVICE);
        let left_over = 1515.0 - sheet.px(USUAL_WIDTH);
        let taken = sheet.panel_width() - sheet.px(PANEL_WIDTH);

        assert!(taken > left_over * 0.6, "{taken} of {left_over}");
        assert!(taken < left_over * 0.7, "{taken} of {left_over}");
    }

    #[test]
    fn the_usual_area_leaves_nothing_for_the_side_panel() {
        let sheet = SheetScale::for_area(USUAL_WIDTH, 748.0, None, DEVICE);

        assert_eq!(sheet.panel_width(), PANEL_WIDTH);
        assert_eq!(sheet.lyrics_text(26.0, 700.0, LINE).size, sheet.px(26.0));
    }

    #[test]
    fn lyrics_grow_with_the_side_panel_up_to_a_limit() {
        let size = |width| {
            SheetScale::for_area(width, 748.0, None, DEVICE)
                .lyrics_text(26.0, 700.0, LINE)
                .size
        };

        assert!(size(1148.0) > size(USUAL_WIDTH));
        assert!(size(1348.0) > size(1148.0));
        assert_eq!(size(2400.0), size(3440.0));
    }

    #[test]
    fn the_side_panel_stops_growing_on_an_ultrawide_screen() {
        let sheet = SheetScale::for_area(5120.0, 1300.0, None, DEVICE);

        assert!(sheet.panel_width() <= sheet.px(PANEL_WIDTH) * MAX_PANEL_WIDENING + 1.0);
    }

    #[test]
    fn a_chosen_width_grows_or_shrinks_the_lyrics_within_limits() {
        let size = |fraction| {
            let share = PanelShare::try_from(fraction).ok();
            assert!(share.is_some());
            SheetScale::for_area(1835.0, 1028.0, share, DEVICE)
                .lyrics_text(26.0, 700.0, LINE)
                .size
        };

        assert!(size(0.3) < size(0.4));
        assert!(size(0.4) < size(0.5));
        assert_eq!(size(0.1), size(0.01));
        assert_eq!(size(0.7), size(0.99));
    }

    #[test]
    fn choosing_the_automatic_width_changes_nothing() {
        for (width, height) in [
            (728.0, 548.0),
            (1048.0, 748.0),
            (1048.0, 1600.0),
            (1515.0, 848.0),
            (3440.0, 1388.0),
        ] {
            let automatic = SheetScale::for_area(width, height, None, DEVICE);
            let share = PanelLimits::for_area(width, height).share(automatic.panel_width());
            let chosen = SheetScale::for_area(width, height, share, DEVICE);

            assert!(share.is_some());
            assert_eq!(chosen.panel_width(), automatic.panel_width());
            assert!((chosen.column_width() - automatic.column_width()).abs() <= 1.0);
        }
    }

    #[test]
    fn growth_stops_at_twice_the_designed_size() {
        let huge = SheetScale::for_area(7680.0, 4320.0, None, DEVICE);

        assert_eq!(huge.px(COVER), COVER * MAX_GROWTH);
    }
}
