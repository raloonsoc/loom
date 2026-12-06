use gpui_kit::{App, BoxShadow, Styled, linear_color_stop, linear_gradient, point, px};

use crate::theme::palette;

const GLASS_ANGLE: f32 = 180.0;
const SHADOW_OFFSET_Y: f32 = 16.0;
const SHADOW_BLUR: f32 = 44.0;
const SHADOW_NEAR_OFFSET_Y: f32 = 2.0;
const SHADOW_NEAR_BLUR: f32 = 6.0;
const HIGHLIGHT_OFFSET_Y: f32 = 1.0;
const HIGHLIGHT_SPREAD: f32 = 0.5;

pub(super) fn glass_surface<E: Styled>(element: E, radius: f32, cx: &App) -> E {
    element
        .rounded(px(radius))
        .border_1()
        .border_color(palette(cx).glass_edge)
        .bg(linear_gradient(
            GLASS_ANGLE,
            linear_color_stop(palette(cx).glass_top, 0.0),
            linear_color_stop(palette(cx).glass_bottom, 1.0),
        ))
        .shadow(vec![
            BoxShadow {
                color: palette(cx).shadow.into(),
                offset: point(px(0.0), px(SHADOW_OFFSET_Y)),
                blur_radius: px(SHADOW_BLUR),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: palette(cx).shadow_near.into(),
                offset: point(px(0.0), px(SHADOW_NEAR_OFFSET_Y)),
                blur_radius: px(SHADOW_NEAR_BLUR),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: palette(cx).glass_highlight.into(),
                offset: point(px(0.0), px(HIGHLIGHT_OFFSET_Y)),
                blur_radius: px(0.0),
                spread_radius: px(HIGHLIGHT_SPREAD),
                inset: true,
            },
        ])
}
