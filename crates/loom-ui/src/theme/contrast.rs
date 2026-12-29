use super::color::Rgba;

pub(crate) const WHITE: Rgba = Rgba {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};
pub(super) const BLACK: Rgba = Rgba {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};
const LINEAR_THRESHOLD: f32 = 0.040_45;
const LINEAR_SLOPE: f32 = 12.92;
const GAMMA_OFFSET: f32 = 0.055;
const GAMMA_SCALE: f32 = 1.055;
const GAMMA: f32 = 2.4;
const RED_WEIGHT: f32 = 0.2126;
const GREEN_WEIGHT: f32 = 0.7152;
const BLUE_WEIGHT: f32 = 0.0722;
const FLARE: f32 = 0.05;

pub(super) fn linear(channel: f32) -> f32 {
    if channel <= LINEAR_THRESHOLD {
        channel / LINEAR_SLOPE
    } else {
        ((channel + GAMMA_OFFSET) / GAMMA_SCALE).powf(GAMMA)
    }
}

pub(super) fn encoded(channel: f32) -> f32 {
    if channel <= LINEAR_THRESHOLD / LINEAR_SLOPE {
        channel * LINEAR_SLOPE
    } else {
        GAMMA_SCALE.mul_add(channel.powf(GAMMA.recip()), -GAMMA_OFFSET)
    }
}

#[must_use]
pub fn luminance(color: Rgba) -> f32 {
    RED_WEIGHT * linear(color.r) + GREEN_WEIGHT * linear(color.g) + BLUE_WEIGHT * linear(color.b)
}

#[must_use]
pub fn contrast(first: Rgba, second: Rgba) -> f32 {
    contrast_between(luminance(first), luminance(second))
}

pub(super) fn contrast_between(first: f32, second: f32) -> f32 {
    (first.max(second) + FLARE) / (first.min(second) + FLARE)
}

#[must_use]
pub fn readable_on(background: Rgba) -> Rgba {
    if contrast(WHITE, background) >= contrast(BLACK, background) {
        WHITE
    } else {
        BLACK
    }
}

#[must_use]
pub fn mix(from: Rgba, to: Rgba, share: f32) -> Rgba {
    let blend = |from: f32, to: f32| from + (to - from) * share;
    Rgba {
        r: blend(from.r, to.r),
        g: blend(from.g, to.g),
        b: blend(from.b, to.b),
        a: from.a,
    }
}

#[must_use]
pub fn lighten(color: Rgba, share: f32) -> Rgba {
    mix(color, WHITE, share)
}

#[must_use]
pub fn darken(color: Rgba, share: f32) -> Rgba {
    mix(color, BLACK, share)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::palette::hex;

    const YELLOW: u32 = 0xe6b8_29ff;
    const NAVY: u32 = 0x1020_60ff;
    const MAXIMUM_CONTRAST: f32 = 21.0;
    const CONTRAST_TOLERANCE: f32 = 0.01;

    #[test]
    fn black_and_white_are_as_far_apart_as_colors_go() {
        assert!((contrast(WHITE, BLACK) - MAXIMUM_CONTRAST).abs() < CONTRAST_TOLERANCE);
        assert!((contrast(BLACK, WHITE) - MAXIMUM_CONTRAST).abs() < CONTRAST_TOLERANCE);
    }

    #[test]
    fn labels_on_a_light_color_turn_black_and_on_a_dark_one_white() {
        assert_eq!(readable_on(hex(YELLOW)), BLACK);
        assert_eq!(readable_on(hex(NAVY)), WHITE);
    }

    #[test]
    fn mixing_moves_each_channel_by_the_share_and_keeps_the_alpha() {
        let grey = mix(BLACK, WHITE, 0.25);

        assert!((grey.r - 0.25).abs() < f32::EPSILON);
        assert!((grey.a - 1.0).abs() < f32::EPSILON);
    }
}
