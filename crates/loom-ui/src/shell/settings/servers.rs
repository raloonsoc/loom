use loom_domain::{CredentialKind, Server};
use rune::{El, Spring, Tx, col, el, icon, row, text};

use super::controls::{
    CARD_PADDING_X, CARD_RADIUS, MEDIUM, NORMAL, SEMIBOLD, TOP_BORDER_SIDES, badge,
};
use crate::theme::gpui_text_style;
use crate::visual::{PillKind, card_surface, text_pill};
use crate::{ActiveTheme, IconName, LibraryContent, Palette, Rgba, Shell};

const SIGN_OUT_ID: &str = "sign-out";
const SIGN_OUT_LABEL: &str = "Sign out";

const HEADER_HEIGHT: f32 = 36.0;
const TABLE_ROW_HEIGHT: f32 = 62.0;
const HEADER_TEXT_SIZE: f32 = 12.0;
const BODY_TEXT_SIZE: f32 = 14.0;
const USER_WIDTH: f32 = 140.0;
const AUTH_WIDTH: f32 = 90.0;
const STATUS_WIDTH: f32 = 120.0;

const FULL_TABLE_PAGE_WIDTH: f32 = 900.0;
const DETAIL_TEXT_SIZE: f32 = 13.0;
const DETAIL_SEPARATOR: &str = " · ";

const SERVER_ICON_BOX: f32 = 32.0;
const SERVER_ICON_RADIUS: f32 = 10.0;
const SERVER_ICON_SIZE: f32 = 16.0;
const SERVER_CELL_GAP: f32 = 12.0;

const PILL_HEIGHT: f32 = 22.0;
const PILL_PADDING_X: f32 = 10.0;
const PILL_GAP: f32 = 6.0;
const PILL_RADIUS: f32 = PILL_HEIGHT / 2.0;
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

    fn colors(self, palette: &Palette) -> (Rgba, Rgba) {
        match self {
            Self::Connected => (palette.positive_surface, palette.playing_accent),
            Self::Connecting => (palette.chip_fill(), palette.muted_text),
            Self::Offline => (palette.danger_surface, palette.danger_text),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Columns {
    All,
    Folded,
}

impl Columns {
    fn for_page(width: f32) -> Self {
        if width < FULL_TABLE_PAGE_WIDTH {
            Self::Folded
        } else {
            Self::All
        }
    }
}

pub(super) fn render(
    server: &Server,
    content: &LibraryContent,
    page_width: f32,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let status = match content {
        LibraryContent::Ready(_) => ServerStatus::Connected,
        LibraryContent::Connecting => ServerStatus::Connecting,
        LibraryContent::Failed(_) => ServerStatus::Offline,
    };
    let columns = Columns::for_page(page_width);
    card_surface(col(), CARD_RADIUS, palette)
        .w_full()
        .clip_rounded(CARD_RADIUS)
        .child(table_header(columns, palette, scale))
        .child(server_row(server, status, columns, palette, scale))
}

fn table_header(columns: Columns, palette: &Palette, scale: f32) -> El {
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
        .px(CARD_PADDING_X)
        .items_center()
        .child(cell(None, COL_SERVER))
        .children((columns == Columns::All).then(|| cell(Some(USER_WIDTH), COL_USER)))
        .children((columns == Columns::All).then(|| cell(Some(AUTH_WIDTH), COL_AUTH)))
        .child(cell(Some(STATUS_WIDTH), COL_STATUS))
}

fn server_row(
    server: &Server,
    status: ServerStatus,
    columns: Columns,
    palette: &Palette,
    scale: f32,
) -> El {
    let (detail, cells) = match columns {
        Columns::All => (None, Some(account_cells(server, palette, scale))),
        Columns::Folded => (Some(account_line(server, palette, scale)), None),
    };
    let address = line(
        server.url.as_str(),
        BODY_TEXT_SIZE,
        SEMIBOLD,
        palette.text,
        scale,
    );
    row()
        .w_full()
        .h(TABLE_ROW_HEIGHT)
        .px(CARD_PADDING_X)
        .items_center()
        .border_layout()
        .border_sides(TOP_BORDER_SIDES, palette.card_line().into())
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .items_center()
                .gap(SERVER_CELL_GAP)
                .child(server_icon(palette))
                .child(col().min_w(0.0).child(address).children(detail)),
        )
        .children(cells.into_iter().flatten())
        .child(
            row()
                .w(STATUS_WIDTH)
                .child(status_pill(status, palette, scale)),
        )
}

fn server_icon(palette: &Palette) -> El {
    row()
        .size(SERVER_ICON_BOX, SERVER_ICON_BOX)
        .center()
        .radius(SERVER_ICON_RADIUS)
        .shrink_by(0.0)
        .fill(palette.chip_fill().into())
        .child(icon(IconName::Server.icon(), SERVER_ICON_SIZE).color(palette.text.into()))
}

fn account_cells(server: &Server, palette: &Palette, scale: f32) -> [El; 2] {
    let user = line(
        &server.username,
        BODY_TEXT_SIZE,
        NORMAL,
        palette.text,
        scale,
    );
    [
        row().w(USER_WIDTH).child(user),
        row()
            .w(AUTH_WIDTH)
            .child(badge(auth_label(server.credential_kind), palette, scale)),
    ]
}

fn account_line(server: &Server, palette: &Palette, scale: f32) -> El {
    let account =
        [server.username.as_str(), auth_label(server.credential_kind)].join(DETAIL_SEPARATOR);
    line(
        &account,
        DETAIL_TEXT_SIZE,
        NORMAL,
        palette.muted_text,
        scale,
    )
}

fn line(content: &str, size: f32, weight: f32, color: Rgba, scale: f32) -> El {
    text(content.to_owned())
        .truncate()
        .motion(Spring::NONE)
        .font(gpui_text_style(size, weight, scale))
        .color(color.into())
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
    text_pill(SIGN_OUT_ID, SIGN_OUT_LABEL, PillKind::Quiet, theme, scale)
        .on_press(|shell: &mut Shell, _: &mut Tx| shell.sign_out())
}
