use std::sync::Arc;

use gpui_kit as gpui;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use loom_domain::{Decade, YearRange};
use loom_subsonic::AlbumListType;

use super::{BrowseKind, BrowseList, BrowseState, GENRES_EMPTY, decade_rows, row_id};
use crate::app_shell::album_filter::AlbumFilter;
use crate::app_shell::album_grid::{AlbumGrid, AlbumLoad};
use crate::app_shell::library::LibraryContent;
use crate::app_shell::sidebar::LibraryView;
use crate::app_shell::test_support::{
    ALBUM_GENRES, FakeConnector, FakeLibrary, click, open_shell, saved_server,
};
use crate::app_shell::{AppShell, Screen};

const SMALL_LIBRARY: usize = 60;
const LARGE_LIBRARY: usize = 3_600;
const FOLK: &str = "Folk";
const SEVENTIES: YearRange = YearRange::new(1970, 1979);
const SEVENTIES_ALBUMS: usize = 10;

struct Opened {
    window: AnyWindowHandle,
    shell: Entity<AppShell>,
    connector: Arc<FakeConnector>,
}

impl Opened {
    fn new(cx: &mut TestAppContext, library: FakeLibrary) -> Option<Self> {
        let connector = Arc::new(FakeConnector::with_library(library));
        let server = saved_server().ok()?;
        let (window, shell) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
        cx.run_until_parked();
        Some(Self {
            window,
            shell,
            connector,
        })
    }

    fn click(&self, cx: &mut TestAppContext, id: impl Into<gpui_kit::ElementId>) -> Option<()> {
        click(cx, self.window, id)?;
        cx.run_until_parked();
        Some(())
    }

    fn list(&self, cx: &TestAppContext, kind: BrowseKind) -> Option<Entity<BrowseList>> {
        cx.read(|cx| match &self.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => Some(match kind {
                BrowseKind::Genres => browser.genres.clone(),
                BrowseKind::Decades => browser.decades.clone(),
            }),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }

    fn filtered(&self, cx: &TestAppContext) -> Option<Entity<AlbumGrid>> {
        cx.read(|cx| match &self.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser.filtered.as_ref().map(|(grid, _)| grid.clone()),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }

    fn open_row(&self, cx: &mut TestAppContext, kind: BrowseKind, filter: &AlbumFilter) {
        let view = match kind {
            BrowseKind::Genres => LibraryView::Genres,
            BrowseKind::Decades => LibraryView::Years,
        };
        assert!(self.click(cx, view.entry_id()).is_some());
        let list = self.list(cx, kind);
        let index = list.and_then(|list| {
            cx.read(|cx| {
                list.read(cx)
                    .rows
                    .iter()
                    .position(|row| row.filter == *filter)
            })
        });
        assert!(index.is_some(), "the list offers {filter:?}");
        let Some(index) = index else { return };
        assert!(self.click(cx, row_id(kind, index)).is_some());
    }
}

#[gpui::test]
fn opening_a_genre_shows_only_its_albums(cx: &mut TestAppContext) {
    let opened = Opened::new(cx, FakeLibrary::with_albums(SMALL_LIBRARY));
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };

    opened.open_row(cx, BrowseKind::Genres, &AlbumFilter::Genre(FOLK.to_owned()));
    let grid = opened.filtered(cx);
    assert!(grid.is_some(), "the genre opens a filtered album grid");
    let Some(grid) = grid else { return };

    let genres: Vec<Option<String>> = cx.read(|cx| {
        grid.read(cx)
            .albums()
            .map(|album| album.genre.clone())
            .collect()
    });
    assert_eq!(genres.len(), SMALL_LIBRARY / ALBUM_GENRES.len());
    assert!(genres.iter().all(|genre| genre.as_deref() == Some(FOLK)));
    assert_eq!(
        opened.connector.library.album_requests().last(),
        Some(&AlbumListType::ByGenre(FOLK.to_owned()))
    );
}

#[gpui::test]
fn opening_a_decade_shows_only_albums_from_its_years(cx: &mut TestAppContext) {
    let opened = Opened::new(cx, FakeLibrary::with_albums(SMALL_LIBRARY));
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };

    let seventies = AlbumFilter::Decade(Decade::containing(SEVENTIES.from()));
    opened.open_row(cx, BrowseKind::Decades, &seventies);
    let grid = opened.filtered(cx);
    assert!(grid.is_some(), "the decade opens a filtered album grid");
    let Some(grid) = grid else { return };

    let years: Vec<Option<u16>> =
        cx.read(|cx| grid.read(cx).albums().map(|album| album.year).collect());
    assert_eq!(years.len(), SEVENTIES_ALBUMS);
    assert!(
        years.iter().all(
            |year| year.is_some_and(|year| (SEVENTIES.from()..=SEVENTIES.to()).contains(&year))
        )
    );
    assert_eq!(
        opened.connector.library.album_requests().last(),
        Some(&AlbumListType::ByYear(SEVENTIES))
    );
}

#[gpui::test]
fn a_genre_with_thousands_of_albums_loads_every_page(cx: &mut TestAppContext) {
    let opened = Opened::new(cx, FakeLibrary::with_albums(LARGE_LIBRARY));
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };

    opened.open_row(cx, BrowseKind::Genres, &AlbumFilter::Genre(FOLK.to_owned()));
    let loaded = opened
        .filtered(cx)
        .map(|grid| cx.read(|cx| (grid.read(cx).album_count(), grid.read(cx).load)));

    assert_eq!(
        loaded,
        Some((LARGE_LIBRARY / ALBUM_GENRES.len(), AlbumLoad::Complete))
    );
}

#[gpui::test]
fn a_server_without_genres_says_so_instead_of_an_empty_list(cx: &mut TestAppContext) {
    let opened = Opened::new(cx, FakeLibrary::without_genres());
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };

    assert!(opened.click(cx, LibraryView::Genres.entry_id()).is_some());
    let shown = opened
        .list(cx, BrowseKind::Genres)
        .map(|list| cx.read(|cx| (list.read(cx).state, list.read(cx).status())));

    assert_eq!(shown, Some((BrowseState::Ready, Some(GENRES_EMPTY))));
}

#[gpui::test]
fn closing_an_album_returns_to_the_filtered_grid(cx: &mut TestAppContext) {
    let opened = Opened::new(cx, FakeLibrary::with_albums(SMALL_LIBRARY));
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };

    opened.open_row(cx, BrowseKind::Genres, &AlbumFilter::Genre(FOLK.to_owned()));
    assert!(
        opened
            .click(cx, crate::app_shell::album_grid::card_id(0))
            .is_some()
    );
    cx.update(|cx| opened.shell.update(cx, AppShell::close_detail));

    let (album_open, filtered_open) = cx.read(|cx| match &opened.shell.read(cx).screen {
        Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } => (browser.album.is_some(), browser.filtered.is_some()),
        Screen::Library { .. } | Screen::Connect(_) => (false, false),
    });
    assert!(!album_open, "the album closes");
    assert!(filtered_open, "the genre grid stays open");
}

#[test]
fn decades_count_albums_newest_first() {
    let rows = decade_rows([1975, 2004, 1971, 2009, 1988].into_iter());
    let shown: Vec<(String, String)> = rows
        .iter()
        .map(|row| (row.title.to_string(), row.detail.to_string()))
        .collect();

    assert_eq!(
        shown,
        [
            ("2000s".to_owned(), "2 albums".to_owned()),
            ("1980s".to_owned(), "1 album".to_owned()),
            ("1970s".to_owned(), "2 albums".to_owned()),
        ]
    );
}
