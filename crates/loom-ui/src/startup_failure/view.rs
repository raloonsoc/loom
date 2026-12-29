use loom_domain::Settings;
use rune::{Cursor, Cx, El, Spring, TextStyle, Tx, col, row, text};

use super::StartupFailureWindow;
use crate::theme::{FOCUS_RING_WIDTH, gpui_text_style};
use crate::visual::button_press;
use crate::visual::hoverable_button;
use crate::{ActiveTheme, Appearance, ContrastLevel, Rgba};

pub(super) const QUIT_BUTTON_ID: &str = "startup-failure-quit";
const QUIT_LABEL: &str = "Quit";

const PADDING: f32 = 32.0;
const TEXT_GAP: f32 = 12.0;
const TITLE_SIZE: f32 = 22.0;
const TITLE_WEIGHT: f32 = 700.0;
const BODY_SIZE: f32 = 14.0;
const BODY_WEIGHT: f32 = 400.0;
const BUTTON_WEIGHT: f32 = 500.0;
const BUTTON_HEIGHT: f32 = 32.0;
const BUTTON_PADDING_X: f32 = 20.0;
const BUTTON_RADIUS: f32 = 6.0;

pub(super) fn render(window: &StartupFailureWindow, cx: &mut Cx<StartupFailureWindow>) -> El {
    let failure = window.failure;
    let theme = system_theme(cx);
    let scale = cx.env().scale;
    let palette = &theme.palette;
    let body = gpui_text_style(BODY_SIZE, BODY_WEIGHT, scale);
    cx.foreground(palette.text.into());
    cx.reduced_motion(cx.system_reduced_motion());

    col()
        .key("startup-failure")
        .w_full()
        .h_full()
        .padding(PADDING)
        .justify_between()
        .fill(palette.page_background.into())
        .child(
            col()
                .w_full()
                .gap(TEXT_GAP)
                .child(paragraph(
                    failure.title(),
                    gpui_text_style(TITLE_SIZE, TITLE_WEIGHT, scale),
                    palette.text,
                ))
                .child(paragraph(failure.cause(), body, palette.text))
                .child(paragraph(failure.remedy(), body, palette.muted_text).selectable(true)),
        )
        .child(row().w_full().justify_end().child(quit_button(
            &theme,
            gpui_text_style(BODY_SIZE, BUTTON_WEIGHT, scale),
        )))
}

fn system_theme(cx: &Cx<StartupFailureWindow>) -> ActiveTheme {
    let settings = Settings::default();
    ActiveTheme::new(
        Appearance::resolve(settings.theme, cx.system_dark()),
        settings.window_material,
        settings.accent,
        ContrastLevel::resolve(
            settings.contrast,
            ContrastLevel::of_system(cx.system_contrast(), cx.system_increased_contrast()),
        ),
    )
}

fn paragraph(content: &'static str, font: TextStyle, color: Rgba) -> El {
    text(content).w_full().wrap().font(font).color(color.into())
}

fn quit_button(theme: &ActiveTheme, font: TextStyle) -> El {
    let colors = theme.button_colors();
    button_press(
        hoverable_button(row(), &colors)
            .key(QUIT_BUTTON_ID)
            .h(BUTTON_HEIGHT)
            .px(BUTTON_PADDING_X)
            .center()
            .radius(BUTTON_RADIUS)
            .cursor(Cursor::Default)
            .focusable(true)
            .keyboard_focus_only()
            .tab_always(true)
            .press_on_return()
            .role("button")
            .label(QUIT_LABEL)
            .focus_ring(FOCUS_RING_WIDTH, 0.0, theme.focus_ring().into())
            .motion(Spring::NONE)
            .on_press(|_: &mut StartupFailureWindow, tx: &mut Tx| tx.quit())
            .child(text(QUIT_LABEL).font(font).color(colors.label.into())),
    )
}
