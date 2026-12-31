use rune::{BackdropBlur, El, Shadow, Spring, el};

use crate::theme::WHITE;
use crate::{Palette, Rgba};

const BORDER_WIDTH: f32 = 1.0;
const GLASS_ANGLE: f32 = 180.0;
const SHINE_SHARE: f32 = 0.42;
const BEHIND_THE_CONTENT: i16 = -1;
const SHADOW_OFFSET_Y: f32 = 16.0;
const SHADOW_BLUR: f32 = 44.0;
const SHADOW_NEAR_OFFSET_Y: f32 = 2.0;
const SHADOW_NEAR_BLUR: f32 = 6.0;
const HIGHLIGHT_OFFSET_Y: f32 = 1.0;
const HIGHLIGHT_SPREAD: f32 = 0.5;
const CSS_BLUR_PER_SIGMA: f32 = 2.0;
const BACKDROP_SIGMA: f32 = 24.0;
const BACKDROP_SATURATION: f32 = 1.6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pane {
    pub(crate) radius: f32,
    pub(crate) fill: Rgba,
    pub(crate) shine: f32,
    pub(crate) edge: Rgba,
    pub(crate) blurred: bool,
}

#[must_use]
pub fn glass_surface(element: El, radius: f32, palette: &Palette) -> El {
    element
        .motion(Spring::NONE)
        .radius(radius)
        .border(BORDER_WIDTH, palette.glass_edge.into())
        .border_layout()
        .backdrop_blur(frosted())
        .linear_gradient(
            GLASS_ANGLE.to_radians(),
            [
                (0.0, palette.glass_top.into()),
                (1.0, palette.glass_bottom.into()),
            ],
        )
        .box_shadow(Shadow {
            y: SHADOW_OFFSET_Y,
            blur: CSS_BLUR_PER_SIGMA * SHADOW_BLUR,
            color: palette.shadow.into(),
            ..Shadow::default()
        })
        .box_shadow(Shadow {
            y: SHADOW_NEAR_OFFSET_Y,
            blur: CSS_BLUR_PER_SIGMA * SHADOW_NEAR_BLUR,
            color: palette.shadow_near.into(),
            ..Shadow::default()
        })
        .box_shadow(Shadow {
            y: HIGHLIGHT_OFFSET_Y,
            spread: HIGHLIGHT_SPREAD,
            color: palette.glass_highlight.into(),
            inset: true,
            ..Shadow::default()
        })
}

#[must_use]
pub(crate) fn glass_pane(element: El, pane: Pane) -> El {
    let element = element
        .motion(Spring::NONE)
        .radius(pane.radius)
        .border(BORDER_WIDTH, pane.edge.into())
        .border_layout()
        .fill(pane.fill.into())
        .children((pane.shine > 0.0).then(|| shine(pane)));
    if pane.blurred {
        element.backdrop_blur(frosted())
    } else {
        element
    }
}

fn shine(pane: Pane) -> El {
    let radius = pane.radius - BORDER_WIDTH;
    let [top, bottom] = [pane.shine, 0.0].map(|a| Rgba { a, ..WHITE }.into());
    el().pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h_frac(SHINE_SHARE)
        .corners([radius, radius, 0.0, 0.0])
        .paint_order(BEHIND_THE_CONTENT)
        .motion(Spring::NONE)
        .a11y_hidden()
        .linear_gradient(GLASS_ANGLE.to_radians(), [(0.0, top), (1.0, bottom)])
}

fn frosted() -> BackdropBlur {
    BackdropBlur::new(BACKDROP_SIGMA).saturate(BACKDROP_SATURATION)
}
