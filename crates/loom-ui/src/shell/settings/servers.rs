use loom_domain::{CredentialKind, Server};
use rune::{Cursor, El, Spring, Tx, col, el, icon, row, text};

use super::controls::{BORDER_WIDTH, MEDIUM, NORMAL, TOP_BORDER_SIDES, badge};
use crate::theme::gpui_text_style;
use crate::visual::button_press;
use crate::{ActiveTheme, IconName, LibraryContent, Palette, Shell};

const SIGN_OUT_ID: &str = "sign-out";
const SIGN_OUT_LABEL: &str = "Sign out";
const SIGN_OUT_HEIGHT: f32 = 32.0;
const SIGN_OUT_PADDING_X: f32 = 14.0;
const SIGN_OUT_RADIUS: f32 = 8.0;
const SIGN_OUT_TEXT_SIZE: f32 = 13.0;

const TABLE_RADIUS: f32 = 12.0;
const HEADER_HEIGHT: f32 = 36.0;
const TABLE_ROW_HEIGHT: f32 = 56.0;
const TABLE_PADDING_X: f32 = 16.0;
const HEADER_TEXT_SIZE: f32 = 12.0;
const BODY_TEXT_SIZE: f32 = 14.0;
const USER_WIDTH: f32 = 140.0;
const AUTH_WIDTH: f32 = 90.0;
const STATUS_WIDTH: f32 = 120.0;

const SERVER_ICON_BOX: f32 = 28.0;
const SERVER_ICON_RADIUS: f32 = 8.0;
const SERVER_ICON_SIZE: f32 = 16.0;
const SERVER_CELL_GAP: f32 = 12.0;

const PILL_HEIGHT: f32 = 22.0;
const PILL_PADDING_X: f32 = 8.0;
const PILL_GAP: f32 = 6.0;
const PILL_RADIUS: f32 = 6.0;
const PILL_DOT_SIZE: f32 = 6.0;
const PILL_DOT_RADIUS: f32 = PILL_DOT_SIZE / 2.0;
const PILL_TEXT_SIZE: f32 = 12.0;

const COL_SERVER: &str = "Server";
const COL_USER: &str = "User";
const COL_AUTH: &str = "Auth";
const COL_STATUS: &str = "Status";
const TOKEN_BADGE: &str = "TOKEN";
const API_KEY_BADGE: &str = "API KEY";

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

    fn colors(self, palette: &Palette) -> (crate::Rgba, crate::Rgba) {
        match self {
            Self::Connected => (palette.positive_surface, palette.playing_accent),
            Self::Connecting => (palette.icon_surface, palette.muted_text),
            Self::Offline => (palette.danger_surface, palette.danger_text),
        }
    }
}

pub(super) fn render(
    server: &Server,
    content: &LibraryContent,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let status = match content {
        LibraryContent::Ready(_) => ServerStatus::Connected,
        LibraryContent::Connecting => ServerStatus::Connecting,
        LibraryContent::Failed(_) => ServerStatus::Offline,
    };
    col()
        .w_full()
        .radius(TABLE_RADIUS)
        .border_layout()
        .border(BORDER_WIDTH, palette.border.into())
        .fill(palette.surface.into())
        .clip_rounded(TABLE_RADIUS)
        .child(table_header(palette, scale))
        .child(server_row(server, status, palette, scale))
}

fn table_header(palette: &Palette, scale: f32) -> El {
    let cell = |width: Option<f32>, label: &'static str| -> El {
        let text_el = text(label)
            .font(gpui_text_style(HEADER_TEXT_SIZE, NORMAL, scale))
            .color(palette.muted_text.into());
        match width {
            Some(width) => row().w(width).child(text_el),
            None => row().grow(1.0).child(text_el),
        }
    };
    row()
        .w_full()
        .h(HEADER_HEIGHT)
        .px(TABLE_PADDING_X)
        .items_center()
        .fill(palette.sidebar_background.into())
        .child(cell(None, COL_SERVER))
        .child(cell(Some(USER_WIDTH), COL_USER))
        .child(cell(Some(AUTH_WIDTH), COL_AUTH))
        .child(cell(Some(STATUS_WIDTH), COL_STATUS))
}

fn server_row(server: &Server, status: ServerStatus, palette: &Palette, scale: f32) -> El {
    row()
        .w_full()
        .h(TABLE_ROW_HEIGHT)
        .px(TABLE_PADDING_X)
        .items_center()
        .border_layout()
        .border_sides(TOP_BORDER_SIDES, palette.border.into())
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .items_center()
                .gap(SERVER_CELL_GAP)
                .child(
                    row()
                        .size(SERVER_ICON_BOX, SERVER_ICON_BOX)
                        .center()
                        .radius(SERVER_ICON_RADIUS)
                        .shrink_by(0.0)
                        .fill(palette.icon_surface.into())
                        .child(
                            icon(IconName::Server.icon(), SERVER_ICON_SIZE)
                                .color(palette.text.into()),
                        ),
                )
                .child(
                    text(server.url.as_str().to_owned())
                        .truncate()
                        .motion(Spring::NONE)
                        .font(gpui_text_style(BODY_TEXT_SIZE, NORMAL, scale))
                        .color(palette.text.into()),
                ),
        )
        .child(
            row().w(USER_WIDTH).child(
                text(server.username.clone())
                    .truncate()
                    .motion(Spring::NONE)
                    .font(gpui_text_style(BODY_TEXT_SIZE, NORMAL, scale))
                    .color(palette.text.into()),
            ),
        )
        .child(
            row()
                .w(AUTH_WIDTH)
                .child(badge(auth_label(server.credential_kind), palette, scale)),
        )
        .child(
            row()
                .w(STATUS_WIDTH)
                .child(status_pill(status, palette, scale)),
        )
}

fn auth_label(kind: CredentialKind) -> &'static str {
    match kind {
        CredentialKind::Password => TOKEN_BADGE,
        CredentialKind::ApiKey => API_KEY_BADGE,
    }
}

fn status_pill(status: ServerStatus, palette: &Palette, scale: f32) -> El {
    let (background, accent) = status.colors(palette);
    row()
        .h(PILL_HEIGHT)
        .px(PILL_PADDING_X)
        .items_center()
        .gap(PILL_GAP)
        .radius(PILL_RADIUS)
        .fill(background.into())
        .child(
            el().size(PILL_DOT_SIZE, PILL_DOT_SIZE)
                .radius(PILL_DOT_RADIUS)
                .fill(accent.into()),
        )
        .child(
            text(status.label())
                .font(gpui_text_style(PILL_TEXT_SIZE, MEDIUM, scale))
                .color(accent.into()),
        )
}

pub(super) fn sign_out_button(theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    let button = row()
        .key(SIGN_OUT_ID)
        .h(SIGN_OUT_HEIGHT)
        .px(SIGN_OUT_PADDING_X)
        .items_center()
        .radius(SIGN_OUT_RADIUS)
        .border_layout()
        .border(BORDER_WIDTH, palette.border.into())
        .fill(palette.surface.into())
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .hover_fill(palette.hover_background.into())
        .on_press(|shell: &mut Shell, _tx: &mut Tx| shell.sign_out())
        .focusable(false)
        .child(
            text(SIGN_OUT_LABEL)
                .font(gpui_text_style(SIGN_OUT_TEXT_SIZE, MEDIUM, scale))
                .color(palette.text.into()),
        );
    button_press(button)
}
