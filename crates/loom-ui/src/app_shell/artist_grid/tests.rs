use std::sync::Arc;

use gpui_kit as gpui;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use loom_domain::ArtistId;

use super::{ArtistGrid, FAILED_LABEL, tile_id};
use crate::app_shell::library::LibraryContent;
use crate::app_shell::sidebar::LibraryView;
use crate::app_shell::test_support::{
    FAKE_ARTISTS, FakeConnector, FakeLibrary, click, open_shell, saved_server,
};
use crate::app_shell::{AppShell, Screen};

const SECOND_ARTIST: usize = 1;

struct Opened {
    window: AnyWindowHandle,
    shell: Entity<AppShell>,
}

impl Opened {
    fn new(cx: &mut TestAppContext, library: FakeLibrary) -> Option<Self> {
        let connector = Arc::new(FakeConnector::with_library(library));
        let server = saved_server().ok()?;
        let (window, shell) = open_shell(cx, connector, Some(server)).ok()?;
        cx.run_until_parked();
        click(cx, window, LibraryView::Artists.entry_id())?;
        Some(Self { window, shell })
    }

    fn grid(&self, cx: &TestAppContext) -> Option<Entity<ArtistGrid>> {
        cx.read(|cx| match &self.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => Some(browser.artists.clone()),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }

    fn opened_artist(&self, cx: &TestAppContext) -> Option<ArtistId> {
        cx.read(|cx| match &self.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser
                .artist
                .as_ref()
                .map(|(page, _)| page.read(cx).id().clone()),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }
}

#[gpui::test]
fn lists_every_artist_on_the_server(cx: &mut TestAppContext) {
    let opened = Opened::new(cx, FakeLibrary::default());
    assert!(opened.is_some(), "the artists view opens");
    let Some(opened) = opened else { return };

    let shown = opened
        .grid(cx)
        .map(|grid| cx.read(|cx| grid.read(cx).artists.len()));

    assert_eq!(shown, Some(FAKE_ARTISTS));
}

#[gpui::test]
fn clicking_an_artist_opens_their_page(cx: &mut TestAppContext) {
    let opened = Opened::new(cx, FakeLibrary::default());
    assert!(opened.is_some(), "the artists view opens");
    let Some(opened) = opened else { return };

    assert!(click(cx, opened.window, tile_id(SECOND_ARTIST)).is_some());

    assert_eq!(
        opened.opened_artist(cx),
        ArtistId::try_from(format!("artist-{SECOND_ARTIST}")).ok()
    );
}

#[gpui::test]
fn says_so_when_the_server_cannot_list_artists(cx: &mut TestAppContext) {
    let library = FakeLibrary::default();
    library.set_offline(true);
    let opened = Opened::new(cx, library);
    assert!(opened.is_some(), "the artists view opens");
    let Some(opened) = opened else { return };

    let status = opened
        .grid(cx)
        .and_then(|grid| cx.read(|cx| grid.read(cx).status()));

    assert_eq!(status, Some(FAILED_LABEL));
}
