use rune::{Cursor, El, Spring, Tx, row, text};

use super::shadow::shadow_layer;
use crate::Palette;
use crate::theme::gpui_text_style;

const SEGMENTED_PADDING: f32 = 2.0;
const SEGMENTED_RADIUS: f32 = 8.0;
const SEGMENT_HEIGHT: f32 = 26.0;
const SEGMENT_PADDING_X: f32 = 12.0;
const SEGMENT_RADIUS: f32 = 6.0;
const SEGMENT_TEXT_SIZE: f32 = 13.0;
const SEGMENT_TEXT_WEIGHT: f32 = 400.0;
const SEGMENT_SELECTED_WEIGHT: f32 = 500.0;
const SEGMENT_SHADOW_SIGMA: f32 = 2.0;
const SEGMENT_SHADOW_OFFSET_Y: f32 = 1.0;
const SEGMENT_SHADOW_SPREAD: f32 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice<T> {
    pub value: T,
    pub id: &'static str,
    pub label: &'static str,
}

#[must_use]
pub fn segmented<S: 'static, T: Copy + PartialEq + 'static>(
    choices: impl IntoIterator<Item = Choice<T>>,
    selected: T,
    palette: &Palette,
    scale: f32,
    on_select: fn(&mut S, T, &mut Tx),
) -> El {
    row()
        .padding(SEGMENTED_PADDING)
        .gap(SEGMENTED_PADDING)
        .radius(SEGMENTED_RADIUS)
        .fill(palette.icon_surface.into())
        .items_center()
        .motion(Spring::NONE)
        .children(choices.into_iter().map(|choice| {
            let is_selected = choice.value == selected;
            let weight = if is_selected {
                SEGMENT_SELECTED_WEIGHT
            } else {
                SEGMENT_TEXT_WEIGHT
            };
            let label = text(choice.label).font(gpui_text_style(SEGMENT_TEXT_SIZE, weight, scale));
            let label = if is_selected {
                label.color(palette.text.into())
            } else {
                label
                    .color(palette.muted_text.into())
                    .group_color(palette.text.into())
            };
            let segment = row()
                .key(choice.id)
                .h(SEGMENT_HEIGHT)
                .px(SEGMENT_PADDING_X)
                .items_center()
                .radius(SEGMENT_RADIUS)
                .cursor(Cursor::Pointer)
                .hover_group()
                .motion(Spring::NONE)
                .child(label)
                .on_press(move |state: &mut S, tx: &mut Tx| {
                    on_select(state, choice.value, tx);
                });
            if is_selected {
                segment
                    .fill(palette.raised_surface.into())
                    .box_shadow(shadow_layer(
                        SEGMENT_SHADOW_OFFSET_Y,
                        SEGMENT_SHADOW_SIGMA,
                        SEGMENT_SHADOW_SPREAD,
                        palette.shadow_near.into(),
                    ))
            } else {
                segment
            }
        }))
}
