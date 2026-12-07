use gpui_kit::component::kbd::Kbd;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, BoxShadow, Context, Div, FontWeight, InteractiveElement, IntoElement,
    Keystroke, ParentElement, SharedString, StatefulInteractiveElement, Styled, TestSupportExt,
    Window, div, point, px,
};

use crate::app_shell::AppShell;
use crate::theme::palette;

const CARD_RADIUS: f32 = 12.0;
const CARD_PADDING_X: f32 = 16.0;
const CARD_HEADER_PADDING_Y: f32 = 14.0;
const CARD_TITLE_SIZE: f32 = 15.0;
const CARD_SUBTITLE_SIZE: f32 = 13.0;
const ROW_MIN_HEIGHT: f32 = 52.0;
const ROW_PADDING_Y: f32 = 10.0;
const ROW_GAP: f32 = 24.0;
const ROW_LABEL_SIZE: f32 = 14.0;
const ROW_DESCRIPTION_SIZE: f32 = 12.0;
const SEGMENTED_PADDING: f32 = 2.0;
const SEGMENTED_RADIUS: f32 = 8.0;
const SEGMENT_HEIGHT: f32 = 26.0;
const SEGMENT_PADDING_X: f32 = 12.0;
const SEGMENT_RADIUS: f32 = 6.0;
const SEGMENT_TEXT_SIZE: f32 = 13.0;
const SEGMENT_SHADOW_BLUR: f32 = 2.0;
const SEGMENT_SHADOW_OFFSET_Y: f32 = 1.0;
const SWITCH_WIDTH: f32 = 36.0;
const SWITCH_HEIGHT: f32 = 20.0;
const SWITCH_KNOB: f32 = 16.0;
const SWITCH_INSET: f32 = 2.0;
const BADGE_PADDING_X: f32 = 6.0;
const BADGE_HEIGHT: f32 = 20.0;
const BADGE_RADIUS: f32 = 4.0;
const BADGE_TEXT_SIZE: f32 = 11.0;
const KEYCAP_GAP: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app_shell) struct Choice<T> {
    pub(in crate::app_shell) value: T,
    pub(in crate::app_shell) id: &'static str,
    pub(in crate::app_shell) label: &'static str,
}

pub(super) fn card(
    title: &'static str,
    subtitle: &'static str,
    rows: impl IntoIterator<Item = AnyElement>,
    cx: &App,
) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .rounded(px(CARD_RADIUS))
        .border_1()
        .border_color(palette(cx).border)
        .bg(palette(cx).surface)
        .overflow_hidden()
        .child(
            div()
                .px(px(CARD_PADDING_X))
                .py(px(CARD_HEADER_PADDING_Y))
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(CARD_TITLE_SIZE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(CARD_SUBTITLE_SIZE))
                        .text_color(palette(cx).muted_text)
                        .child(subtitle),
                ),
        )
        .children(rows)
}

pub(super) fn row(
    label: &'static str,
    description: Option<&'static str>,
    control: impl IntoElement,
    cx: &App,
) -> AnyElement {
    div()
        .min_h(px(ROW_MIN_HEIGHT))
        .px(px(CARD_PADDING_X))
        .py(px(ROW_PADDING_Y))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(ROW_GAP))
        .border_t_1()
        .border_color(palette(cx).border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().text_size(px(ROW_LABEL_SIZE)).child(label))
                .when_some(description, |text, description| {
                    text.child(
                        div()
                            .text_size(px(ROW_DESCRIPTION_SIZE))
                            .text_color(palette(cx).muted_text)
                            .child(description),
                    )
                }),
        )
        .child(div().flex_none().child(control))
        .into_any_element()
}

pub(in crate::app_shell) fn segmented<T>(
    choices: impl IntoIterator<Item = Choice<T>>,
    selected: T,
    on_select: fn(&mut AppShell, T, &mut Window, &mut Context<AppShell>),
    cx: &Context<AppShell>,
) -> impl IntoElement
where
    T: Copy + PartialEq + 'static,
{
    let theme = palette(cx);
    div()
        .p(px(SEGMENTED_PADDING))
        .flex()
        .gap(px(SEGMENTED_PADDING))
        .rounded(px(SEGMENTED_RADIUS))
        .bg(theme.icon_surface)
        .children(choices.into_iter().map(|choice| {
            let value = choice.value;
            div()
                .id(choice.id)
                .test_support()
                .h(px(SEGMENT_HEIGHT))
                .px(px(SEGMENT_PADDING_X))
                .flex()
                .items_center()
                .rounded(px(SEGMENT_RADIUS))
                .text_size(px(SEGMENT_TEXT_SIZE))
                .cursor_pointer()
                .when_else(
                    value == selected,
                    |segment| {
                        segment
                            .bg(theme.raised_surface)
                            .font_weight(FontWeight::MEDIUM)
                            .shadow(vec![BoxShadow {
                                color: theme.shadow_near.into(),
                                offset: point(px(0.0), px(SEGMENT_SHADOW_OFFSET_Y)),
                                blur_radius: px(SEGMENT_SHADOW_BLUR),
                                spread_radius: px(0.0),
                                inset: false,
                            }])
                    },
                    |segment| {
                        segment
                            .text_color(theme.muted_text)
                            .hover(move |style| style.text_color(theme.text))
                    },
                )
                .on_click(cx.listener(move |shell, _, window, cx| {
                    on_select(shell, value, window, cx);
                }))
                .child(choice.label)
        }))
}

pub(super) fn switch(
    id: &'static str,
    on: bool,
    on_toggle: fn(&mut AppShell, &mut Context<AppShell>),
    cx: &Context<AppShell>,
) -> impl IntoElement {
    let theme = palette(cx);
    div()
        .id(id)
        .test_support()
        .w(px(SWITCH_WIDTH))
        .h(px(SWITCH_HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .px(px(SWITCH_INSET))
        .rounded_full()
        .cursor_pointer()
        .bg(if on {
            theme.switch_on
        } else {
            theme.switch_off
        })
        .when(on, Styled::justify_end)
        .on_click(cx.listener(move |shell, _, _, cx| on_toggle(shell, cx)))
        .child(
            div()
                .size(px(SWITCH_KNOB))
                .rounded_full()
                .bg(theme.switch_knob),
        )
}

pub(super) fn badge(label: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .h(px(BADGE_HEIGHT))
        .px(px(BADGE_PADDING_X))
        .flex()
        .items_center()
        .rounded(px(BADGE_RADIUS))
        .bg(palette(cx).icon_surface)
        .text_size(px(BADGE_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(palette(cx).muted_text)
        .child(label.into())
}

pub(super) fn keycaps(keys: &'static str, cx: &App) -> impl IntoElement {
    let label = match Keystroke::parse_with_os(keys, cx.platform_info().os) {
        Ok(keystroke) => Kbd::format(&keystroke),
        Err(error) => {
            tracing::warn!(%error, keys, "a shortcut could not be shown");
            keys.to_owned()
        }
    };
    div().flex().gap(px(KEYCAP_GAP)).child(badge(label, cx))
}
