use loom_domain::{Server, StartView};

use super::connect::ConnectForm;
use super::library::Browser;
use super::settings::SettingsSection;
use super::sidebar::LibraryView;
use crate::ConnectError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Library(LibraryView),
    Settings(SettingsSection),
}

impl From<StartView> for Page {
    fn from(view: StartView) -> Self {
        Self::Library(LibraryView::from(view))
    }
}

pub enum Screen {
    Connect(Box<ConnectForm>),
    Library {
        server: Server,
        page: Page,
        content: LibraryContent,
    },
}

pub enum LibraryContent {
    Connecting,
    Ready(Box<Browser>),
    Failed(ConnectError),
}
