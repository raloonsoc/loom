use rune::{Color, El, Shadow, Spring};

const BLUR_PER_SIGMA: f32 = 2.0;
const SHADOW_INK: f32 = 0.1;

struct Elevation {
    y: f32,
    sigma: f32,
    spread: f32,
}

const SMALL: [Elevation; 2] = [
    Elevation {
        y: 1.0,
        sigma: 3.0,
        spread: 0.0,
    },
    Elevation {
        y: 1.0,
        sigma: 2.0,
        spread: -1.0,
    },
];

const MEDIUM: [Elevation; 2] = [
    Elevation {
        y: 4.0,
        sigma: 6.0,
        spread: -1.0,
    },
    Elevation {
        y: 2.0,
        sigma: 4.0,
        spread: -2.0,
    },
];

fn layer(elevation: &Elevation) -> Shadow {
    Shadow {
        x: 0.0,
        y: elevation.y,
        blur: elevation.sigma * BLUR_PER_SIGMA,
        spread: elevation.spread,
        color: Color::BLACK.alpha(SHADOW_INK),
        inset: false,
    }
}

#[must_use]
pub fn shadow_sm(element: El) -> El {
    SMALL
        .iter()
        .fold(element.motion(Spring::NONE), |element, elevation| {
            element.box_shadow(layer(elevation))
        })
}

#[must_use]
pub fn shadow_md(element: El) -> El {
    MEDIUM
        .iter()
        .fold(element.motion(Spring::NONE), |element, elevation| {
            element.box_shadow(layer(elevation))
        })
}

#[must_use]
pub fn shadow_layer(y: f32, sigma: f32, spread: f32, color: Color) -> Shadow {
    Shadow {
        x: 0.0,
        y,
        blur: sigma * BLUR_PER_SIGMA,
        spread,
        color,
        inset: false,
    }
}
