use rune::TextStyle;

use crate::theme::gpui_text_style;

pub(super) const COLUMN_PADDING_Y: f32 = 40.0;
const USUAL_WIDTH: f32 = 1048.0;
const PLAYING_STACK_HEIGHT: f32 = 740.0;
const USUAL_GROWTH: f32 = 1.0;
const MAX_GROWTH: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::shell) struct SheetScale {
    growth: f32,
    device: f32,
}

impl SheetScale {
    pub(in crate::shell) fn for_area(width: f32, height: f32, device: f32) -> Self {
        let across = width / USUAL_WIDTH;
        let down = (height - 2.0 * COLUMN_PADDING_Y) / PLAYING_STACK_HEIGHT;
        Self {
            growth: across.min(down).clamp(USUAL_GROWTH, MAX_GROWTH),
            device,
        }
    }

    #[cfg(test)]
    pub(in crate::shell) const fn usual(device: f32) -> Self {
        Self {
            growth: USUAL_GROWTH,
            device,
        }
    }

    pub(in crate::shell) fn px(self, points: f32) -> f32 {
        (points * self.growth).round()
    }

    pub(in crate::shell) fn text(self, size: f32, weight: f32) -> TextStyle {
        gpui_text_style(self.px(size), weight, self.device)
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
    fn growth_stops_at_twice_the_designed_size() {
        let huge = SheetScale::for_area(7680.0, 4320.0, DEVICE);

        assert_eq!(huge.px(COVER), COVER * MAX_GROWTH);
    }
}
