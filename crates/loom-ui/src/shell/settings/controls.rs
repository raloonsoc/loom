use rune::{Cursor, El, Spring, Tx, col, el, row as h_row, text};

use crate::keymap::shortcut_label;
use crate::theme::gpui_text_style;
use crate::{Palette, Shell};

pub(super) const NORMAL: f32 = 400.0;
pub(super) const MEDIUM: f32 = 500.0;
pub(super) const SEMIBOLD: f32 = 600.0;
pub(super) const BOLD: f32 = 700.0;
pub(super) const BORDER_WIDTH: f32 = 1.0;
pub(super) const TOP_BORDER_SIDES: [f32; 4] = [BORDER_WIDTH, 0.0, 0.0, 0.0];

const CARD_RADIUS: f32 = 12.0;
const CARD_PADDING_X: f32 = 16.0;
const CARD_HEADER_PADDING_Y: f32 = 14.0;
const CARD_TITLE_SIZE: f32 = 15.0;
const CARD_SUBTITLE_SIZE: f32 = 13.0;
pub(super) const ROW_MIN_HEIGHT: f32 = 52.0;
const ROW_PADDING_X: f32 = 16.0;
const ROW_PADDING_Y: f32 = 10.0;
const ROW_GAP: f32 = 24.0;
const ROW_LABEL_SIZE: f32 = 14.0;
const ROW_DESCRIPTION_SIZE: f32 = 12.0;
const SWITCH_WIDTH: f32 = 36.0;
const SWITCH_HEIGHT: f32 = 20.0;
const SWITCH_KNOB: f32 = 16.0;
const SWITCH_INSET: f32 = 2.0;
const SWITCH_RADIUS: f32 = SWITCH_HEIGHT / 2.0;
const SWITCH_KNOB_RADIUS: f32 = SWITCH_KNOB / 2.0;
const BADGE_PADDING_X: f32 = 6.0;
const BADGE_HEIGHT: f32 = 20.0;
const BADGE_RADIUS: f32 = 4.0;
const BADGE_TEXT_SIZE: f32 = 11.0;
const KEYCAP_GAP: f32 = 4.0;
const NOTE_PADDING_X: f32 = 16.0;
const NOTE_PADDING_Y: f32 = 14.0;
const NOTE_TEXT_SIZE: f32 = 13.0;

pub(super) fn card(
    title: &str,
    subtitle: &str,
    rows: impl IntoIterator<Item = El>,
    palette: &Palette,
    scale: f32,
) -> El {
    col()
        .w_full()
        .radius(CARD_RADIUS)
        .border_layout()
        .border(BORDER_WIDTH, palette.border.into())
        .fill(palette.surface.into())
        .clip_rounded(CARD_RADIUS)
        .child(
            col()
                .w_full()
                .px(CARD_PADDING_X)
                .py(CARD_HEADER_PADDING_Y)
                .child(
                    text(title.to_owned())
                        .w_full()
                        .wrap()
                        .font(gpui_text_style(CARD_TITLE_SIZE, SEMIBOLD, scale))
                        .color(palette.text.into()),
                )
                .child(
                    text(subtitle.to_owned())
                        .w_full()
                        .wrap()
                        .font(gpui_text_style(CARD_SUBTITLE_SIZE, NORMAL, scale))
                        .color(palette.muted_text.into()),
                ),
        )
        .children(rows)
}

pub(super) fn row(
    label: &str,
    description: Option<&str>,
    control: El,
    palette: &Palette,
    scale: f32,
) -> El {
    let left = col()
        .grow(1.0)
        .min_w(0.0)
        .child(
            text(label.to_owned())
                .w_full()
                .wrap()
                .font(gpui_text_style(ROW_LABEL_SIZE, NORMAL, scale))
                .color(palette.text.into()),
        )
        .children(description.map(|desc| {
            text(desc.to_owned())
                .w_full()
                .wrap()
                .font(gpui_text_style(ROW_DESCRIPTION_SIZE, NORMAL, scale))
                .color(palette.muted_text.into())
        }));
    h_row()
        .w_full()
        .min_h(ROW_MIN_HEIGHT)
        .px(ROW_PADDING_X)
        .py(ROW_PADDING_Y)
        .items_center()
        .justify_between()
        .gap(ROW_GAP)
        .border_layout()
        .border_sides(TOP_BORDER_SIDES, palette.border.into())
        .child(left)
        .child(h_row().shrink_by(0.0).child(control))
}

pub(super) fn switch(
    key: &str,
    on: bool,
    palette: &Palette,
    on_toggle: fn(&mut Shell, &mut Tx),
) -> El {
    let track = h_row()
        .key(key.to_owned())
        .w(SWITCH_WIDTH)
        .h(SWITCH_HEIGHT)
        .shrink_by(0.0)
        .items_center()
        .px(SWITCH_INSET)
        .radius(SWITCH_RADIUS)
        .fill(if on {
            palette.switch_on.into()
        } else {
            palette.switch_off.into()
        })
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .on_press(on_toggle)
        .focusable(false);
    let track = if on { track.justify_end() } else { track };
    track.child(
        el().size(SWITCH_KNOB, SWITCH_KNOB)
            .radius(SWITCH_KNOB_RADIUS)
            .fill(palette.switch_knob.into()),
    )
}

pub(super) fn badge(label: impl Into<String>, palette: &Palette, scale: f32) -> El {
    h_row()
        .h(BADGE_HEIGHT)
        .px(BADGE_PADDING_X)
        .items_center()
        .radius(BADGE_RADIUS)
        .fill(palette.icon_surface.into())
        .child(
            text(label.into())
                .font(gpui_text_style(BADGE_TEXT_SIZE, MEDIUM, scale))
                .color(palette.muted_text.into()),
        )
}

pub(super) fn keycaps(keys: &str, palette: &Palette, scale: f32) -> El {
    h_row()
        .items_center()
        .gap(KEYCAP_GAP)
        .child(badge(shortcut_label(keys), palette, scale))
}

pub(super) fn note(body: &str, palette: &Palette, scale: f32) -> El {
    h_row()
        .w_full()
        .px(NOTE_PADDING_X)
        .py(NOTE_PADDING_Y)
        .border_layout()
        .border_sides(TOP_BORDER_SIDES, palette.border.into())
        .child(
            text(body.to_owned())
                .w_full()
                .wrap()
                .font(gpui_text_style(NOTE_TEXT_SIZE, NORMAL, scale))
                .color(palette.muted_text.into()),
        )
}
