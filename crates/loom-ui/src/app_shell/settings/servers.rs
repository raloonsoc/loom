use gpui_kit::{
    AnyElement, App, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Rgba, StatefulInteractiveElement, Styled, TestSupportExt, div, px, svg,
};
use loom_domain::{CredentialKind, Server};

use super::controls::badge;
use crate::app_shell::AppShell;
use crate::app_shell::library::LibraryContent;
use crate::assets::IconName;
use crate::theme::palette;

pub(super) const SIGN_OUT_ID: &str = "sign-out";
const SIGN_OUT_LABEL: &str = "Sign out";
const SERVER_COLUMN: &str = "Server";
const USER_COLUMN: &str = "User";
const AUTH_COLUMN: &str = "Auth";
const STATUS_COLUMN: &str = "Status";
const TOKEN_AUTH: &str = "TOKEN";
const API_KEY_AUTH: &str = "API KEY";

const TABLE_RADIUS: f32 = 12.0;
const HEADER_HEIGHT: f32 = 36.0;
const ROW_HEIGHT: f32 = 56.0;
const CELL_PADDING_X: f32 = 16.0;
const HEADER_TEXT_SIZE: f32 = 12.0;
const BODY_TEXT_SIZE: f32 = 14.0;
const USER_WIDTH: f32 = 140.0;
const AUTH_WIDTH: f32 = 90.0;
const STATUS_WIDTH: f32 = 120.0;
const SERVER_GAP: f32 = 12.0;
const SERVER_ICON_BOX: f32 = 28.0;
const SERVER_ICON_RADIUS: f32 = 8.0;
const SERVER_ICON_SIZE: f32 = 16.0;
const PILL_HEIGHT: f32 = 22.0;
const PILL_PADDING_X: f32 = 8.0;
const PILL_GAP: f32 = 6.0;
const PILL_RADIUS: f32 = 6.0;
const PILL_DOT: f32 = 6.0;
const PILL_TEXT_SIZE: f32 = 12.0;
const BUTTON_HEIGHT: f32 = 32.0;
const BUTTON_PADDING_X: f32 = 14.0;
const BUTTON_RADIUS: f32 = 8.0;
const BUTTON_TEXT_SIZE: f32 = 13.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ServerStatus {
    Connected,
    Connecting,
    Offline,
}

impl ServerStatus {
    const fn label(self) -> &'static str {
        match self {
            Self::Connected => "Connected",
            Self::Connecting => "Connecting",
            Self::Offline => "Offline",
        }
    }

    fn colors(self, cx: &App) -> (Rgba, Rgba) {
        let theme = palette(cx);
        match self {
            Self::Connected => (theme.positive_surface, theme.playing_accent),
            Self::Connecting => (theme.icon_surface, theme.muted_text),
            Self::Offline => (theme.danger_surface, theme.danger_text),
        }
    }
}

impl From<&LibraryContent> for ServerStatus {
    fn from(content: &LibraryContent) -> Self {
        match content {
            LibraryContent::Ready(_) => Self::Connected,
            LibraryContent::Connecting => Self::Connecting,
            LibraryContent::Failed(_) => Self::Offline,
        }
    }
}

impl AppShell {
    pub(super) fn render_servers(
        server: &Server,
        content: &LibraryContent,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = palette(cx);
        div()
            .w_full()
            .flex()
            .flex_col()
            .rounded(px(TABLE_RADIUS))
            .border_1()
            .border_color(theme.border)
            .bg(theme.surface)
            .overflow_hidden()
            .child(
                table_row(HEADER_HEIGHT)
                    .bg(theme.sidebar_background)
                    .text_size(px(HEADER_TEXT_SIZE))
                    .text_color(theme.muted_text)
                    .child(div().flex_1().child(SERVER_COLUMN))
                    .child(div().w(px(USER_WIDTH)).child(USER_COLUMN))
                    .child(div().w(px(AUTH_WIDTH)).child(AUTH_COLUMN))
                    .child(div().w(px(STATUS_WIDTH)).child(STATUS_COLUMN)),
            )
            .child(
                table_row(ROW_HEIGHT)
                    .border_t_1()
                    .border_color(theme.border)
                    .text_size(px(BODY_TEXT_SIZE))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(SERVER_GAP))
                            .child(
                                div()
                                    .size(px(SERVER_ICON_BOX))
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(SERVER_ICON_RADIUS))
                                    .bg(theme.icon_surface)
                                    .child(
                                        svg()
                                            .path(IconName::Server.path())
                                            .size(px(SERVER_ICON_SIZE))
                                            .text_color(theme.text),
                                    ),
                            )
                            .child(div().truncate().child(server.url.as_str().to_owned())),
                    )
                    .child(
                        div()
                            .w(px(USER_WIDTH))
                            .truncate()
                            .child(server.username.clone()),
                    )
                    .child(
                        div()
                            .w(px(AUTH_WIDTH))
                            .flex()
                            .child(badge(auth_label(server.credential_kind), cx)),
                    )
                    .child(
                        div()
                            .w(px(STATUS_WIDTH))
                            .flex()
                            .child(status_pill(ServerStatus::from(content), cx)),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_sign_out(cx: &Context<Self>) -> AnyElement {
        let theme = palette(cx);
        div()
            .id(SIGN_OUT_ID)
            .test_support()
            .h(px(BUTTON_HEIGHT))
            .px(px(BUTTON_PADDING_X))
            .flex()
            .items_center()
            .rounded(px(BUTTON_RADIUS))
            .border_1()
            .border_color(theme.border)
            .bg(theme.surface)
            .text_size(px(BUTTON_TEXT_SIZE))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(move |style| style.bg(theme.hover_background))
            .on_click(cx.listener(|shell, _, window, cx| shell.sign_out(window, cx)))
            .child(SIGN_OUT_LABEL)
            .into_any_element()
    }
}

const fn auth_label(kind: CredentialKind) -> &'static str {
    match kind {
        CredentialKind::Password => TOKEN_AUTH,
        CredentialKind::ApiKey => API_KEY_AUTH,
    }
}

fn table_row(height: f32) -> Div {
    div()
        .h(px(height))
        .px(px(CELL_PADDING_X))
        .flex()
        .items_center()
}

fn status_pill(status: ServerStatus, cx: &App) -> impl IntoElement {
    let (surface, accent) = status.colors(cx);
    div()
        .h(px(PILL_HEIGHT))
        .px(px(PILL_PADDING_X))
        .flex()
        .items_center()
        .gap(px(PILL_GAP))
        .rounded(px(PILL_RADIUS))
        .bg(surface)
        .text_size(px(PILL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(accent)
        .child(div().size(px(PILL_DOT)).rounded_full().bg(accent))
        .child(status.label())
}
