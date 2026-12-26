use std::ops::ControlFlow;
use std::time::{Duration, SystemTime};

use super::library::{AlbumSlot, PageId};
use super::screen::{Page, Screen};
use super::sidebar::LibraryView;
use super::{LibraryContent, Shell};
use crate::background::Change;

pub const LIBRARY_REFRESH_INTERVAL: Duration = Duration::from_mins(5);
const LIBRARY_REFRESH_TASK: &str = "loom-library-refresh";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RefreshTarget {
    Album(PageId),
    AlbumList(AlbumSlot, PageId),
    Playlist(PageId),
    Artist(PageId),
    Genres,
    Home,
    Favorites,
    Folders,
    Artists,
    Radio,
    Podcasts,
    None,
}

impl Shell {
    pub fn refresh_library(&mut self) {
        self.refresh_library_at(SystemTime::now());
    }

    pub(in crate::shell) fn refresh_library_at(&mut self, now: SystemTime) {
        self.reload_playlists();
        let Some((owner, target)) = self.refresh_target() else {
            return;
        };
        match target {
            RefreshTarget::Album(page) => self.reload_album_detail(owner, page),
            RefreshTarget::AlbumList(slot, page) => {
                self.refresh_album_list(owner, slot, page);
            }
            RefreshTarget::Playlist(page) => {
                self.start_playlist_load(owner, page);
            }
            RefreshTarget::Artist(page) => self.load_artist(owner, page),
            RefreshTarget::Genres => self.load_genres(),
            RefreshTarget::Home => self.reload_home_at(now),
            RefreshTarget::Favorites => self.reload_favorites(),
            RefreshTarget::Folders => self.reload_folders(),
            RefreshTarget::Artists => self.load_artists(),
            RefreshTarget::Radio => self.reload_radio(),
            RefreshTarget::Podcasts => self.reload_podcasts(),
            RefreshTarget::None => {}
        }
    }

    fn refresh_target(&self) -> Option<(PageId, RefreshTarget)> {
        let Screen::Library {
            page: Page::Library(view),
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return None;
        };
        let owner = browser.id;
        let target = if let Some(album) = &browser.album {
            RefreshTarget::Album(album.id)
        } else if let Some(artist) = &browser.artist {
            RefreshTarget::Artist(artist.id)
        } else if let Some(filtered) = &browser.filtered {
            RefreshTarget::AlbumList(AlbumSlot::Filtered, filtered.id)
        } else {
            match view {
                LibraryView::Albums | LibraryView::Years => browser
                    .view_page(LibraryView::Albums)
                    .map_or(RefreshTarget::None, |page| {
                        RefreshTarget::AlbumList(AlbumSlot::View(LibraryView::Albums), page.id)
                    }),
                LibraryView::Genres => RefreshTarget::Genres,
                LibraryView::Home => RefreshTarget::Home,
                LibraryView::Artists => RefreshTarget::Artists,
                LibraryView::Favorites => RefreshTarget::Favorites,
                LibraryView::Folders => RefreshTarget::Folders,
                LibraryView::Radio => RefreshTarget::Radio,
                LibraryView::Podcasts => RefreshTarget::Podcasts,
                LibraryView::Playlists => browser
                    .playlist
                    .as_ref()
                    .map_or(RefreshTarget::None, |page| RefreshTarget::Playlist(page.id)),
            }
        };
        Some((owner, target))
    }

    pub(crate) fn start_library_refresh(&mut self, owner: PageId) {
        let background = self.background.clone();
        let ticked = background.every(
            LIBRARY_REFRESH_TASK,
            LIBRARY_REFRESH_INTERVAL,
            move |shell: &mut Shell, tx: &mut rune::Tx| {
                if shell.browser_owned(owner).is_some() {
                    shell.refresh_library_at(tx.wall_time());
                }
                ControlFlow::Continue(Change::Silent)
            },
        );
        match ticked {
            Ok(task) => self.replace_refresh_task(owner, task),
            Err(error) => tracing::warn!(%error, "could not schedule the library refresh"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use loom_domain::{Settings, StartView};
    use rune::{Key, KeyEvent, KeyPlatform, Mods, Runtime};

    use super::LIBRARY_REFRESH_INTERVAL;
    use crate::ServerConnector;
    use crate::background::manual::ManualExecutor;
    use crate::fixtures::{FakeConnector, FakeLibrary};
    use crate::shell::library::{AlbumLoad, Browser};
    use crate::shell::sidebar::LibraryView;
    use crate::shell::test_support::{click, library_runtime, open_library, pump, settle};
    use crate::shell::title_bar::REFRESH_ID;
    use crate::shell::{LibraryContent, Screen, Shell};

    const ALBUMS: usize = 3;
    const SCROLL_ALBUMS: usize = 40;
    const ONE_SECOND: Duration = Duration::from_secs(1);

    fn albums_settings() -> Settings {
        Settings {
            start_view: StartView::Albums,
            ..Settings::default()
        }
    }

    fn albums_count(runtime: &Runtime<Shell>) -> Option<(usize, AlbumLoad)> {
        let browser: &Browser = runtime.state.browser()?;
        let list = browser.view_page(LibraryView::Albums)?.albums.as_ref()?;
        Some((list.albums.len(), list.load))
    }

    fn wait(runtime: &mut Runtime<Shell>, executor: &ManualExecutor, delta: Duration) {
        executor.advance(delta);
        runtime.frame(0.0);
        pump(runtime, executor);
        runtime.frame(0.0);
    }

    fn press_f5(runtime: &mut Runtime<Shell>) {
        runtime.set_key_platform(KeyPlatform::Mac);
        runtime.key(KeyEvent {
            key: Key::Function(5),
            mods: Mods::default(),
        });
        runtime.frame(0.0);
    }

    #[test]
    fn the_album_list_picks_up_new_server_albums_on_its_own() {
        let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_albums(
            SCROLL_ALBUMS,
        )));
        let connection: Arc<dyn ServerConnector> = Arc::clone(&connector) as _;
        let Some((mut runtime, executor)) = library_runtime(connection, albums_settings()) else {
            unreachable!("the test setup is available");
        };
        pump(&mut runtime, &executor);
        settle(&mut runtime);
        let page = runtime.state.shown_page_id();
        let scroll = runtime
            .state
            .browser()
            .and_then(|browser| browser.view_page(LibraryView::Albums))
            .map(|page| page.scroll.key().to_owned());
        let Some(scroll) = scroll else {
            unreachable!("the test setup is available");
        };
        runtime.wheel(600.0, 400.0, -40.0);
        runtime.frame(1.0 / 60.0);
        runtime.frame(0.5);
        let saved = runtime.scroll_offset_f64(&scroll).map_or(0.0, |(_, y)| y);
        assert!(saved > 0.0);

        connector.library.add_album();
        wait(
            &mut runtime,
            &executor,
            LIBRARY_REFRESH_INTERVAL.saturating_sub(ONE_SECOND),
        );
        assert_eq!(
            albums_count(&runtime),
            Some((SCROLL_ALBUMS, AlbumLoad::Complete))
        );

        wait(&mut runtime, &executor, ONE_SECOND);
        assert_eq!(
            albums_count(&runtime),
            Some((SCROLL_ALBUMS + 1, AlbumLoad::Complete))
        );
        assert_eq!(runtime.state.shown_page_id(), page);
        assert_eq!(
            runtime.scroll_offset_f64(&scroll).map_or(0.0, |(_, y)| y),
            saved
        );
    }

    #[test]
    fn f5_refreshes_the_grid_without_clearing_it_first() {
        let Some((mut runtime, executor, connector)) =
            open_library(FakeLibrary::default(), albums_settings())
        else {
            unreachable!("the test setup is available");
        };
        connector.library.add_album();
        press_f5(&mut runtime);
        assert_eq!(
            albums_count(&runtime),
            Some((ALBUMS, AlbumLoad::Complete)),
            "the old albums stay on screen while the refresh runs"
        );
        pump(&mut runtime, &executor);
        assert_eq!(
            albums_count(&runtime),
            Some((ALBUMS + 1, AlbumLoad::Complete))
        );
    }

    #[test]
    fn the_title_bar_button_refreshes_the_library() {
        let Some((mut runtime, executor, connector)) =
            open_library(FakeLibrary::default(), albums_settings())
        else {
            unreachable!("the test setup is available");
        };
        connector.library.add_album();
        click(&mut runtime, REFRESH_ID);
        assert_eq!(albums_count(&runtime), Some((ALBUMS, AlbumLoad::Complete)));
        pump(&mut runtime, &executor);
        assert_eq!(
            albums_count(&runtime),
            Some((ALBUMS + 1, AlbumLoad::Complete))
        );
    }

    #[test]
    fn returning_to_albums_reloads_the_grid() {
        let Some((mut runtime, executor, connector)) =
            open_library(FakeLibrary::default(), albums_settings())
        else {
            unreachable!("the test setup is available");
        };
        click(&mut runtime, LibraryView::Favorites.entry_id());
        connector.library.add_album();
        click(&mut runtime, LibraryView::Albums.entry_id());
        pump(&mut runtime, &executor);
        assert_eq!(
            albums_count(&runtime),
            Some((ALBUMS + 1, AlbumLoad::Complete))
        );
    }

    #[test]
    fn the_refresh_timer_dies_with_the_browser() {
        let Some((mut runtime, executor, connector)) =
            open_library(FakeLibrary::default(), albums_settings())
        else {
            unreachable!("the test setup is available");
        };
        let requests = connector.library.album_requests().len();
        runtime.update(|shell, _| {
            if let Screen::Library { content, .. } = &mut shell.screen {
                *content = LibraryContent::Connecting;
            }
        });
        runtime.frame(0.0);
        connector.library.add_album();
        executor.advance(LIBRARY_REFRESH_INTERVAL);
        runtime.frame(0.0);
        pump(&mut runtime, &executor);
        assert_eq!(connector.library.album_requests().len(), requests);
    }
}
