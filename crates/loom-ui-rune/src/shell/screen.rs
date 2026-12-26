use loom_domain::{Server, StartView};
use rune::{El, col, el, text};

use super::Shell;
use super::connect::ConnectForm;
use crate::theme::gpui_text_style;
use crate::{ActiveTheme, ConnectError, Session};

const CONNECTING_LABEL: &str = "Connecting to";
const CONNECTING_PAGE_KEY: &str = "page-connecting";
const EMPTY_PAGE_KEY: &str = "page-empty";
const FAILED_PAGE_KEY: &str = "page-failed";
const PAGE_PADDING: f32 = 40.0;
const SECTION_GAP: f32 = 8.0;
const TITLE_SIZE: f32 = 32.0;
const TITLE_WEIGHT: f32 = 700.0;
const BODY_SIZE: f32 = 14.0;
const BODY_WEIGHT: f32 = 400.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum LibraryView {
    #[default]
    Home,
    Albums,
    Artists,
}

impl LibraryView {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Home => "Listen now",
            Self::Albums => "Albums",
            Self::Artists => "Artists",
        }
    }
}

impl From<StartView> for LibraryView {
    fn from(view: StartView) -> Self {
        match view {
            StartView::Home => Self::Home,
            StartView::Albums => Self::Albums,
            StartView::Artists => Self::Artists,
        }
    }
}

pub enum Screen {
    Connect(Box<ConnectForm>),
    Library {
        server: Server,
        content: LibraryContent,
    },
}

pub enum LibraryContent {
    Connecting,
    Ready(Box<Session>),
    Failed(ConnectError),
}

pub(super) fn render_library(shell: &Shell, theme: &ActiveTheme, scale: f32) -> El {
    let Screen::Library { server, content } = &shell.screen else {
        return el();
    };
    let view = LibraryView::from(shell.settings.start_view);
    match content {
        LibraryContent::Connecting => placeholder(
            CONNECTING_PAGE_KEY,
            view.label(),
            format!("{CONNECTING_LABEL} {}…", server.url.as_str()),
            false,
            theme,
            scale,
        ),
        LibraryContent::Failed(error) => placeholder(
            FAILED_PAGE_KEY,
            view.label(),
            error.to_string(),
            true,
            theme,
            scale,
        ),
        LibraryContent::Ready(_) => el().key(EMPTY_PAGE_KEY),
    }
}

fn placeholder(
    key: &'static str,
    title: &'static str,
    message: String,
    failed: bool,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let message_color = if failed {
        theme.palette.danger_text
    } else {
        theme.palette.muted_text
    };
    col()
        .key(key)
        .w_full()
        .h_full()
        .padding(PAGE_PADDING)
        .gap(SECTION_GAP)
        .fill(theme.palette.surface.into())
        .child(
            text(title)
                .w_full()
                .wrap()
                .font(gpui_text_style(TITLE_SIZE, TITLE_WEIGHT, scale))
                .color(theme.palette.text.into()),
        )
        .child(
            text(message)
                .w_full()
                .wrap()
                .font(gpui_text_style(BODY_SIZE, BODY_WEIGHT, scale))
                .color(message_color.into()),
        )
}
