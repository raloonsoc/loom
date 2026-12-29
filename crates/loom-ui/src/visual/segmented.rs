use rune::{Cursor, El, Spring, Tx, row, text};

use super::selection::outline_selected;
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
const DISABLED_OPACITY: f32 = 0.5;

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
    segments(choices, selected, palette, scale, |segment, value| {
        segment
            .cursor(Cursor::Pointer)
            .on_press(move |state: &mut S, tx: &mut Tx| on_select(state, value, tx))
    })
}

pub(crate) fn disabled_segmented<T: Copy + PartialEq>(
    choices: impl IntoIterator<Item = Choice<T>>,
    selected: T,
    palette: &Palette,
    scale: f32,
) -> El {
    let (palette, opacity) = palette.unavailable(DISABLED_OPACITY);
    segments(choices, selected, &palette, scale, |segment, _| {
        segment.aria_disabled(true)
    })
    .opacity(opacity)
}

fn segments<T: Copy + PartialEq>(
    choices: impl IntoIterator<Item = Choice<T>>,
    selected: T,
    palette: &Palette,
    scale: f32,
    behave: impl Fn(El, T) -> El,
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
                .hover_group()
                .motion(Spring::NONE)
                .child(label);
            let segment = behave(segment, choice.value);
            if is_selected {
                outline_selected(segment, palette)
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
