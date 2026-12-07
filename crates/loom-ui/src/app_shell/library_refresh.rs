use std::time::Duration;

use gpui_kit::{Context, Task};

use super::album_detail::AlbumPage;
use super::album_grid::AlbumGrid;
use super::artist_grid::ArtistGrid;
use super::artist_page::ArtistPage;
use super::browse_list::BrowseList;
use super::favorites::FavoritesView;
use super::folder_view::FolderView;
use super::home::HomePage;
use super::library::LibraryContent;
use super::playlist_page::PlaylistPage;
use super::playlists::Playlists;
use super::podcast_view::PodcastView;
use super::radio_view::RadioView;
use super::sidebar::LibraryView;
use super::{AppShell, Page, Screen};

pub(super) const LIBRARY_REFRESH_INTERVAL: Duration = Duration::from_mins(5);

impl AppShell {
    pub(super) fn refresh_library(&self, cx: &mut Context<Self>) {
        let Screen::Library {
            page: Page::Library(view),
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return;
        };
        browser.playlists.update(cx, Playlists::reload);
        if let Some((album, _)) = &browser.album {
            album.update(cx, AlbumPage::reload);
            return;
        }
        if let Some((artist, _)) = &browser.artist {
            artist.update(cx, ArtistPage::reload);
            return;
        }
        if let Some((grid, _)) = &browser.filtered {
            grid.update(cx, AlbumGrid::refresh);
            return;
        }
        match view {
            LibraryView::Albums | LibraryView::Years => browser.grid.update(cx, AlbumGrid::refresh),
            LibraryView::Home => browser.home.update(cx, HomePage::reload),
            LibraryView::Genres => browser.genres.update(cx, BrowseList::reload),
            LibraryView::Favorites => browser.favorites.update(cx, FavoritesView::reload),
            LibraryView::Folders => browser.extras.folder_view.update(cx, FolderView::reload),
            LibraryView::Radio => browser.extras.radio.update(cx, RadioView::reload),
            LibraryView::Podcasts => browser.extras.podcasts.update(cx, PodcastView::reload),
            LibraryView::Playlists => {
                if let Some((playlist, _)) = &browser.playlist {
                    playlist.update(cx, PlaylistPage::reload);
                }
            }
            LibraryView::Artists => browser.artists.update(cx, ArtistGrid::reload),
        }
    }

    pub(super) fn schedule_library_refresh(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |shell, cx| {
            loop {
                cx.background_executor()
                    .timer(LIBRARY_REFRESH_INTERVAL)
                    .await;
                if shell
                    .update(cx, |shell, cx| shell.refresh_library(cx))
                    .is_err()
                {
                    return;
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext};
    use loom_domain::{PlaylistId, TrackId};
    use loom_subsonic::PlaylistChanges;

    use super::LIBRARY_REFRESH_INTERVAL;
    use crate::app_shell::album_grid::{AlbumGrid, AlbumLoad};
    use crate::app_shell::library::Browser;
    use crate::app_shell::playlist_shelf::entry_id;
    use crate::app_shell::sidebar::LibraryView;
    use crate::app_shell::test_support::{
        FakeConnector, FakeLibrary, click, open_shell, saved_server,
    };
    use crate::app_shell::title_bar::REFRESH_ID;
    use crate::app_shell::{AppShell, LibraryContent, Screen};
    use crate::music_library::MusicLibrary;

    const INITIAL_ALBUMS: usize = 3;
    const SHORT_PLAYLIST: usize = 1;
    const ADDED_TRACK: &str = "album-0-track-2";
    const ONE_SECOND: std::time::Duration = std::time::Duration::from_secs(1);

    struct Opened {
        window: AnyWindowHandle,
        shell: Entity<AppShell>,
        connector: Arc<FakeConnector>,
    }

    impl Opened {
        fn browser<T>(
            &self,
            cx: &TestAppContext,
            read: impl Fn(&Browser, &gpui_kit::App) -> Option<T>,
        ) -> Option<T> {
            cx.read(|cx| match &self.shell.read(cx).screen {
                Screen::Library {
                    content: LibraryContent::Ready(browser),
                    ..
                } => read(browser, cx),
                Screen::Library { .. } | Screen::Connect(_) => None,
            })
        }

        fn grid(&self, cx: &TestAppContext) -> Option<(usize, AlbumLoad)> {
            self.browser(cx, |browser, cx| {
                let grid: &AlbumGrid = browser.grid.read(cx);
                Some((grid.album_count(), grid.load))
            })
        }

        fn press_without_settling(&self, cx: &mut TestAppContext, keys: &str) {
            let pressed = cx.update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.press(keys, cx);
            });
            assert!(pressed.is_ok(), "the window is open");
        }
    }

    fn wait(cx: &mut TestAppContext, time: std::time::Duration) {
        cx.executor().advance_clock(time);
        cx.run_until_parked();
    }

    fn open_library(cx: &mut TestAppContext) -> Option<Opened> {
        let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_albums(
            INITIAL_ALBUMS,
        )));
        let server = saved_server().ok()?;
        let (window, shell) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
        cx.run_until_parked();
        Some(Opened {
            window,
            shell,
            connector,
        })
    }

    #[gpui::test]
    fn the_album_grid_picks_up_new_server_albums_on_its_own(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        opened.connector.library.add_album();
        wait(cx, LIBRARY_REFRESH_INTERVAL.saturating_sub(ONE_SECOND));
        assert_eq!(opened.grid(cx), Some((INITIAL_ALBUMS, AlbumLoad::Complete)));

        wait(cx, ONE_SECOND);
        assert_eq!(
            opened.grid(cx),
            Some((INITIAL_ALBUMS + 1, AlbumLoad::Complete))
        );
    }

    #[gpui::test]
    fn f5_refreshes_the_grid_without_clearing_it_first(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        opened.connector.library.add_album();
        opened.press_without_settling(cx, "f5");
        assert_eq!(
            opened.grid(cx),
            Some((INITIAL_ALBUMS, AlbumLoad::Complete)),
            "the old albums stay on screen while the refresh runs"
        );

        cx.run_until_parked();
        assert_eq!(
            opened.grid(cx),
            Some((INITIAL_ALBUMS + 1, AlbumLoad::Complete))
        );
    }

    #[gpui::test]
    fn the_title_bar_button_refreshes_the_library(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        opened.connector.library.add_album();
        assert!(click(cx, opened.window, REFRESH_ID).is_some());

        assert_eq!(
            opened.grid(cx),
            Some((INITIAL_ALBUMS + 1, AlbumLoad::Complete))
        );
    }

    #[gpui::test]
    fn returning_to_albums_reloads_the_grid(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert!(click(cx, opened.window, LibraryView::Favorites.entry_id()).is_some());

        opened.connector.library.add_album();
        assert!(click(cx, opened.window, LibraryView::Albums.entry_id()).is_some());

        assert_eq!(
            opened.grid(cx),
            Some((INITIAL_ALBUMS + 1, AlbumLoad::Complete))
        );
    }

    #[gpui::test]
    fn an_open_playlist_follows_edits_made_elsewhere(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert!(click(cx, opened.window, entry_id(SHORT_PLAYLIST)).is_some());
        let before = opened.browser(cx, |browser, cx| {
            Some(
                browser
                    .playlist
                    .as_ref()?
                    .0
                    .read(cx)
                    .tracks
                    .read(cx)
                    .tracks()
                    .len(),
            )
        });

        let added = PlaylistId::try_from(format!("playlist-{SHORT_PLAYLIST}"))
            .ok()
            .zip(TrackId::try_from(ADDED_TRACK).ok());
        assert!(added.is_some(), "the ids are valid");
        let Some((playlist, track)) = added else {
            return;
        };
        let edited = opened.connector.library.update_playlist(
            &playlist,
            &PlaylistChanges {
                added: vec![track],
                ..PlaylistChanges::default()
            },
        );
        assert!(edited.is_ok(), "the server applies the edit");
        wait(cx, LIBRARY_REFRESH_INTERVAL);

        let after = opened.browser(cx, |browser, cx| {
            let page = browser.playlist.as_ref()?.0.read(cx);
            let count = browser
                .playlists
                .read(cx)
                .entries
                .iter()
                .find(|entry| entry.id == playlist)?
                .track_count;
            Some((page.tracks.read(cx).tracks().len(), count))
        });
        let expected =
            before.map(|tracks| (tracks + 1, u32::try_from(tracks + 1).unwrap_or_default()));
        assert_eq!(after, expected);
    }
}
