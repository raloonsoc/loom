use std::f32::consts::GOLDEN_RATIO;

use rune::TextStyle;

const HALF_DEVICE_PIXEL: f32 = 0.5;
const MIN_DEVICE_PIXELS: f32 = 1.0;

#[must_use]
pub(crate) fn snap_line_height(points: f32, scale: f32) -> f32 {
    if !points.is_finite() || !scale.is_finite() || scale <= 0.0 {
        return points;
    }
    (points * scale - HALF_DEVICE_PIXEL)
        .ceil()
        .max(MIN_DEVICE_PIXELS)
        / scale
}

#[must_use]
pub(crate) fn gpui_text_style(size: f32, weight: f32, scale: f32) -> TextStyle {
    TextStyle::new(size, weight).lh(snap_line_height(size * GOLDEN_RATIO, scale))
}

#[must_use]
pub(crate) fn gpui_scaled_text_style(size: f32, weight: f32, factor: f32, scale: f32) -> TextStyle {
    TextStyle::new(size, weight).lh(snap_line_height(size * factor, scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY_SIZE: f32 = 14.0;
    const BODY_WEIGHT: f32 = 400.0;
    const BUTTON_FACTOR: f32 = 1.25;

    #[test]
    fn line_heights_snap_to_device_pixels_like_gpui() {
        assert_eq!(snap_line_height(BODY_SIZE * GOLDEN_RATIO, 2.0), 22.5);
        assert_eq!(snap_line_height(BODY_SIZE * GOLDEN_RATIO, 1.0), 23.0);
        assert_eq!(snap_line_height(17.5, 1.0), 17.0);
        assert_eq!(snap_line_height(17.5, 2.0), 17.5);
        assert_eq!(gpui_text_style(BODY_SIZE, BODY_WEIGHT, 2.0).line_px(), 22.5);
        assert_eq!(
            gpui_scaled_text_style(BODY_SIZE, BODY_WEIGHT, BUTTON_FACTOR, 2.0).line_px(),
            17.5
        );
    }
}
