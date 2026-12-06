use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Rgba,
    StatefulInteractiveElement, Styled, Subscription, TestSupportExt, Window, div, px, rgb,
};
use loom_domain::{AccentColor, HexColor, Hue, Settings};

use super::controls::row;
use crate::app_shell::AppShell;
use crate::theme::{hue_color, palette};

const ACCENT_LABEL: &str = "Accent";
const ACCENT_DESCRIPTION: &str = "Colors play buttons, switches and progress";
const CUSTOM_LABEL: &str = "Custom color";
const CUSTOM_DESCRIPTION: &str = "Any #rrggbb color, labels on it stay readable";
const CUSTOM_PLACEHOLDER: &str = "#rrggbb";
pub(super) const ACCENT_THEME_ID: &str = "accent-theme";
pub(super) const CUSTOM_ACCENT_INPUT_ID: &str = "accent-custom";
const SWATCH_SIZE: f32 = 24.0;
const SWATCH_DOT: f32 = 16.0;
const SWATCH_GAP: f32 = 6.0;
const SWATCH_RING: f32 = 2.0;
const CUSTOM_GAP: f32 = 8.0;
const FIELD_WIDTH: f32 = 112.0;

pub(super) const fn swatch_id(hue: Hue) -> &'static str {
    match hue {
        Hue::Blue => "accent-blue",
        Hue::Purple => "accent-purple",
        Hue::Pink => "accent-pink",
        Hue::Red => "accent-red",
        Hue::Orange => "accent-orange",
        Hue::Yellow => "accent-yellow",
        Hue::Green => "accent-green",
        Hue::Teal => "accent-teal",
    }
}

pub(super) fn custom_accent_field(
    settings: Settings,
    window: &mut Window,
    cx: &mut Context<AppShell>,
) -> (Entity<InputState>, Subscription) {
    let typed = match settings.accent {
        AccentColor::Custom(color) => color.to_string(),
        AccentColor::Theme | AccentColor::Swatch(_) => String::new(),
    };
    let field = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(CUSTOM_PLACEHOLDER)
            .default_value(typed)
    });
    let typing = cx.subscribe_in(&field, window, AppShell::on_custom_accent_typed);
    (field, typing)
}

impl AppShell {
    fn on_custom_accent_typed(
        &mut self,
        field: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        let Ok(color) = field.read(cx).value().trim().parse::<HexColor>() else {
            return;
        };
        self.pick_accent(AccentColor::Custom(color), window, cx);
    }

    fn pick_accent(&mut self, accent: AccentColor, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.accent != accent {
            self.change_look(|settings| settings.accent = accent, window, cx);
        }
    }

    pub(super) fn render_accent_rows(&self, cx: &Context<Self>) -> [AnyElement; 2] {
        [
            row(
                ACCENT_LABEL,
                Some(ACCENT_DESCRIPTION),
                self.render_swatches(cx),
                cx,
            ),
            row(
                CUSTOM_LABEL,
                Some(CUSTOM_DESCRIPTION),
                self.render_custom_accent(),
                cx,
            ),
        ]
    }

    fn render_swatches(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = palette(cx);
        let monochrome = self.render_swatch(
            ACCENT_THEME_ID,
            AccentColor::Theme,
            split_dot(theme.text, theme.page_background).into_any_element(),
            cx,
        );
        let hues = Hue::ALL.map(|hue| {
            self.render_swatch(
                swatch_id(hue),
                AccentColor::Swatch(hue),
                dot(hue_color(hue)).into_any_element(),
                cx,
            )
        });
        div()
            .flex()
            .items_center()
            .gap(px(SWATCH_GAP))
            .child(monochrome)
            .children(hues)
    }

    fn render_swatch(
        &self,
        id: &'static str,
        accent: AccentColor,
        sample: AnyElement,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = palette(cx);
        let ring = if self.settings.accent == accent {
            theme.text
        } else {
            theme.border
        };
        div()
            .id(id)
            .test_support()
            .size(px(SWATCH_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .border(px(SWATCH_RING))
            .border_color(ring)
            .on_click(cx.listener(move |shell, _, window, cx| {
                shell.pick_accent(accent, window, cx);
            }))
            .child(sample)
            .into_any_element()
    }

    fn render_custom_accent(&self) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(CUSTOM_GAP))
            .when_some(custom_color(self.settings.accent), |row, color| {
                row.child(dot(color))
            })
            .child(
                div().w(px(FIELD_WIDTH)).child(
                    Input::new(&self.controls.custom_accent)
                        .id(CUSTOM_ACCENT_INPUT_ID)
                        .aria_label(CUSTOM_LABEL),
                ),
            )
    }
}

fn custom_color(accent: AccentColor) -> Option<Rgba> {
    match accent {
        AccentColor::Custom(color) => Some(rgb(color.rgb())),
        AccentColor::Theme | AccentColor::Swatch(_) => None,
    }
}

fn dot(color: Rgba) -> impl IntoElement {
    div().size(px(SWATCH_DOT)).rounded_full().bg(color)
}

fn split_dot(left: Rgba, right: Rgba) -> impl IntoElement {
    div()
        .size(px(SWATCH_DOT))
        .rounded_full()
        .overflow_hidden()
        .flex()
        .child(div().w_1_2().h_full().bg(left))
        .child(div().w_1_2().h_full().bg(right))
}
