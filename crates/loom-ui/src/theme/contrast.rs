use gpui_kit::Rgba;

const WHITE: Rgba = Rgba {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};
const BLACK: Rgba = Rgba {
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

fn linear(channel: f32) -> f32 {
    if channel <= LINEAR_THRESHOLD {
        channel / LINEAR_SLOPE
    } else {
        ((channel + GAMMA_OFFSET) / GAMMA_SCALE).powf(GAMMA)
    }
}

pub(super) fn luminance(color: Rgba) -> f32 {
    RED_WEIGHT * linear(color.r) + GREEN_WEIGHT * linear(color.g) + BLUE_WEIGHT * linear(color.b)
}

pub(crate) fn contrast(first: Rgba, second: Rgba) -> f32 {
    let (first, second) = (luminance(first), luminance(second));
    (first.max(second) + FLARE) / (first.min(second) + FLARE)
}

pub(super) fn readable_on(background: Rgba) -> Rgba {
    if contrast(WHITE, background) >= contrast(BLACK, background) {
        WHITE
    } else {
        BLACK
    }
}

pub(super) fn mix(from: Rgba, to: Rgba, share: f32) -> Rgba {
    let blend = |from: f32, to: f32| from + (to - from) * share;
    Rgba {
        r: blend(from.r, to.r),
        g: blend(from.g, to.g),
        b: blend(from.b, to.b),
        a: from.a,
    }
}

pub(super) fn lighten(color: Rgba, share: f32) -> Rgba {
    mix(color, WHITE, share)
}

pub(super) fn darken(color: Rgba, share: f32) -> Rgba {
    mix(color, BLACK, share)
}

#[cfg(test)]
mod tests {
    use gpui_kit::rgb;

    use super::*;

    const YELLOW: u32 = 0x00e6_b829;
    const NAVY: u32 = 0x0010_2060;
    const MAXIMUM_CONTRAST: f32 = 21.0;

    #[test]
    fn black_and_white_are_as_far_apart_as_colors_go() {
        assert!((contrast(WHITE, BLACK) - MAXIMUM_CONTRAST).abs() < 0.01);
        assert!((contrast(BLACK, WHITE) - MAXIMUM_CONTRAST).abs() < 0.01);
    }

    #[test]
    fn labels_on_a_light_color_turn_black_and_on_a_dark_one_white() {
        assert_eq!(readable_on(rgb(YELLOW)), BLACK);
        assert_eq!(readable_on(rgb(NAVY)), WHITE);
    }

    #[test]
    fn mixing_moves_each_channel_by_the_share_and_keeps_the_alpha() {
        let grey = mix(BLACK, WHITE, 0.25);

        assert!((grey.r - 0.25).abs() < f32::EPSILON);
        assert!((grey.a - 1.0).abs() < f32::EPSILON);
    }
}
