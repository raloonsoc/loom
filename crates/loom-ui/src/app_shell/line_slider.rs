use gpui_kit::base::slider::{Slider, SliderIndicator, SliderState, SliderTrack};
use gpui_kit::{App, Entity, IntoElement, ParentElement, Styled, div, px, relative};

use crate::theme::palette;

const LINE_HIT_HEIGHT: f32 = 16.0;
const LINE_HEIGHT: f32 = 3.0;

pub(super) fn render_line(
    state: &Entity<SliderState>,
    disabled: bool,
    cx: &App,
) -> impl IntoElement {
    let filled = state.read(cx).percentage().end;
    Slider::new(state).disabled(disabled).w_full().child(
        SliderTrack::new(state)
            .disabled(disabled)
            .w_full()
            .h(px(LINE_HIT_HEIGHT))
            .flex()
            .items_center()
            .cursor_pointer()
            .child(
                SliderIndicator::new(state)
                    .relative()
                    .w_full()
                    .h(px(LINE_HEIGHT))
                    .rounded_full()
                    .bg(palette(cx).line_track)
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left_0()
                            .w(relative(filled))
                            .rounded_full()
                            .bg(palette(cx).accent),
                    ),
            ),
    )
}
