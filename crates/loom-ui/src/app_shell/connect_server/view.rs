use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::{
    AnyElement, App, Context, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, Styled, div, px, svg,
};
use loom_domain::CredentialKind;

use super::{
    API_KEY_INPUT_ID, API_KEY_METHOD_ID, ConnectFailure, ConnectForm, ConnectStatus,
    PASSWORD_INPUT_ID, PASSWORD_METHOD_ID, SUBMIT_BUTTON_ID, URL_INPUT_ID, USERNAME_INPUT_ID,
};
use crate::app_shell::AppShell;
use crate::app_shell::settings::controls::{Choice, segmented};
use crate::assets::IconName;
use crate::theme::palette;

const TITLE: &str = "Connect to a server";
const SUBTITLE: &str =
    "Loom streams from Subsonic and OpenSubsonic servers like Navidrome, Gonic, and Airsonic.";
const URL_LABEL: &str = "Server URL";
const USERNAME_LABEL: &str = "Username";
const PASSWORD_LABEL: &str = "Password";
const API_KEY_LABEL: &str = "API key";
const METHOD_LABEL: &str = "Sign in with";
const PASSWORD_METHOD_LABEL: &str = "Password";
const API_KEY_METHOD_LABEL: &str = "API key";
const SUBMIT_LABEL: &str = "Connect";
const CONNECTING_LABEL: &str = "Connecting…";

const ERROR_ID: &str = "connect-error";

const CARD_WIDTH: f32 = 420.0;
const CARD_PADDING: f32 = 32.0;
const CARD_RADIUS: f32 = 16.0;
const SECTION_GAP: f32 = 24.0;
const FIELD_GAP: f32 = 16.0;
const LABEL_GAP: f32 = 6.0;
const ICON_BOX_SIZE: f32 = 40.0;
const ICON_BOX_RADIUS: f32 = 10.0;
const ICON_SIZE: f32 = 20.0;
const TITLE_SIZE: f32 = 26.0;
const BODY_SIZE: f32 = 14.0;
const LABEL_SIZE: f32 = 13.0;
const ERROR_PADDING: f32 = 12.0;
const ERROR_RADIUS: f32 = 10.0;
const ERROR_DOT_SIZE: f32 = 8.0;

impl AppShell {
    pub(in crate::app_shell) fn render_connect(
        form: &ConnectForm,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let connecting = form.status == ConnectStatus::Connecting;

        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(CARD_WIDTH))
                    .p(px(CARD_PADDING))
                    .flex()
                    .flex_col()
                    .gap(px(SECTION_GAP))
                    .bg(palette(cx).surface)
                    .border_1()
                    .border_color(palette(cx).border)
                    .rounded(px(CARD_RADIUS))
                    .shadow_sm()
                    .child(Self::render_connect_header(cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(FIELD_GAP))
                            .child(Self::render_field(
                                URL_LABEL,
                                URL_INPUT_ID,
                                &form.url,
                                connecting,
                            ))
                            .child(Self::render_credential_kind(form, cx))
                            .children(Self::render_credential_fields(form, connecting)),
                    )
                    .children(match form.status {
                        ConnectStatus::Failed(failure) => Some(Self::render_failure(failure, cx)),
                        ConnectStatus::Idle | ConnectStatus::Connecting => None,
                    })
                    .child(
                        Button::new(SUBMIT_BUTTON_ID)
                            .primary()
                            .w_full()
                            .label(if connecting {
                                CONNECTING_LABEL
                            } else {
                                SUBMIT_LABEL
                            })
                            .loading(connecting)
                            .on_click(cx.listener(|shell, _, window, cx| {
                                shell.submit_connect(window, cx);
                            })),
                    ),
            )
    }

    fn render_credential_kind(form: &ConnectForm, cx: &Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(LABEL_SIZE))
                    .font_weight(FontWeight::MEDIUM)
                    .child(METHOD_LABEL),
            )
            .child(segmented(
                [
                    Choice {
                        value: CredentialKind::Password,
                        id: PASSWORD_METHOD_ID,
                        label: PASSWORD_METHOD_LABEL,
                    },
                    Choice {
                        value: CredentialKind::ApiKey,
                        id: API_KEY_METHOD_ID,
                        label: API_KEY_METHOD_LABEL,
                    },
                ],
                form.credential_kind,
                Self::select_credential_kind,
                cx,
            ))
    }

    fn render_credential_fields(form: &ConnectForm, connecting: bool) -> Vec<AnyElement> {
        match form.credential_kind {
            CredentialKind::Password => vec![
                Self::render_field(
                    USERNAME_LABEL,
                    USERNAME_INPUT_ID,
                    &form.username,
                    connecting,
                )
                .into_any_element(),
                Self::render_field(
                    PASSWORD_LABEL,
                    PASSWORD_INPUT_ID,
                    &form.password,
                    connecting,
                )
                .into_any_element(),
            ],
            CredentialKind::ApiKey => vec![
                Self::render_field(API_KEY_LABEL, API_KEY_INPUT_ID, &form.api_key, connecting)
                    .into_any_element(),
            ],
        }
    }

    fn render_connect_header(cx: &App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(LABEL_GAP))
            .child(
                div()
                    .size(px(ICON_BOX_SIZE))
                    .mb(px(FIELD_GAP))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(ICON_BOX_RADIUS))
                    .bg(palette(cx).icon_surface)
                    .child(
                        svg()
                            .path(IconName::Server.path())
                            .size(px(ICON_SIZE))
                            .text_color(palette(cx).text),
                    ),
            )
            .child(
                div()
                    .text_size(px(TITLE_SIZE))
                    .font_weight(FontWeight::BOLD)
                    .child(TITLE),
            )
            .child(
                div()
                    .text_size(px(BODY_SIZE))
                    .text_color(palette(cx).muted_text)
                    .child(SUBTITLE),
            )
    }

    fn render_field(
        label: &'static str,
        id: &'static str,
        input: &Entity<InputState>,
        disabled: bool,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(LABEL_GAP))
            .child(
                div()
                    .text_size(px(LABEL_SIZE))
                    .font_weight(FontWeight::MEDIUM)
                    .child(label),
            )
            .child(
                Input::new(input)
                    .id(id)
                    .aria_label(label)
                    .disabled(disabled),
            )
    }

    fn render_failure(failure: ConnectFailure, cx: &App) -> impl IntoElement {
        div()
            .id(ERROR_ID)
            .p(px(ERROR_PADDING))
            .flex()
            .flex_col()
            .gap(px(LABEL_GAP))
            .rounded(px(ERROR_RADIUS))
            .border_1()
            .border_color(palette(cx).danger_border)
            .bg(palette(cx).danger_surface)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(LABEL_GAP))
                    .text_size(px(BODY_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette(cx).danger_text)
                    .child(
                        div()
                            .size(px(ERROR_DOT_SIZE))
                            .rounded_full()
                            .bg(palette(cx).danger),
                    )
                    .child(failure.title()),
            )
            .child(
                div()
                    .text_size(px(LABEL_SIZE))
                    .text_color(palette(cx).danger_text)
                    .child(SharedString::from(failure.to_string())),
            )
    }
}
