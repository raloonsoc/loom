use std::sync::Arc;
use std::time::SystemTime;

use jiff::tz::TimeZone;
use loom_domain::{AlbumSort, HomeShelf};
use loom_subsonic::{AlbumListType, Page as ListPage};
use rune::Tx;

use super::made_for_you::{MixSource, fetch_mix};
use super::on_this_day::fetch_catalog;
use super::row_arrows::{Direction, page_row};
use super::shelves::{HomeRow, SeeAll};
use crate::background::{Change, Task};
use crate::shell::Shell;
use crate::shell::library::AlbumSlot;
use crate::shell::library::{PageId, home_caption};
use crate::shell::screen::{Page, Screen};
use crate::shell::{LibraryContent, LibraryView};

const SHELF_SIZE: u16 = 12;
const FIRST_PAGE_INDEX: u32 = 0;
const ZERO_START: usize = 0;
pub(super) const HOME_SHELF_TASK: &str = "loom-home-shelf";
const HOME_MIX_TASK: &str = "loom-home-mix";
const HOME_CATALOG_TASK: &str = "loom-home-catalog";
const HOME_PLAY_TASK: &str = "loom-home-featured-play";

impl Shell {
    pub(in crate::shell) fn load_home_if_shown(&mut self, now: SystemTime) {
        let shown = matches!(
            &self.screen,
            Screen::Library {
                page: Page::Library(LibraryView::Home),
                content: LibraryContent::Ready(_),
                ..
            }
        );
        if shown {
            self.reload_home_at(now);
        }
    }

    pub(in crate::shell) fn reload_home_at(&mut self, now: SystemTime) {
        let Ok(list_page) = ListPage::new(SHELF_SIZE, FIRST_PAGE_INDEX) else {
            return;
        };
        let Some(browser) = self.browser_mut() else {
            return;
        };
        let owner = browser.id;
        browser.home.reload_state(now);
        browser.home_caption = home_caption(now, TimeZone::system());
        self.start_on_this_day(owner);
        self.start_local_mixes(owner);
        let mut tasks = Vec::new();
        for kind in HomeShelf::ALL {
            if let Some(task) = self.start_shelf_load(owner, kind, list_page) {
                tasks.push(task);
            }
        }
        if let Some(browser) = self.browser_owned_mut(owner) {
            browser.home.loading = tasks;
        }
    }

    fn start_shelf_load(&mut self, owner: PageId, kind: HomeShelf, page: ListPage) -> Option<Task> {
        let library = Arc::clone(&self.browser_owned(owner)?.library);
        let task = self.background.run(
            HOME_SHELF_TASK,
            move || library.albums(&kind.into(), page),
            move |shell: &mut Shell, result, _tx| {
                match shell.browser_owned_mut(owner) {
                    Some(browser) => {
                        browser.home.finish_shelf(kind, result);
                        if let Some(cover) = browser.home.featured_cover().cloned() {
                            browser.covers.request_colors(&cover);
                        }
                    }
                    None => return Change::Silent,
                }
                if kind == HomeShelf::MostPlayed {
                    shell.start_fallback_mixes(owner);
                }
                Change::Visible
            },
        );
        match task {
            Ok(task) => Some(task),
            Err(error) => {
                tracing::warn!(%error, ?kind, "could not schedule a home shelf load");
                None
            }
        }
    }

    fn start_on_this_day(&mut self, owner: PageId) {
        let should_fetch = self
            .browser_owned_mut(owner)
            .is_some_and(|browser| browser.home.prepare_on_this_day());
        if !should_fetch {
            return;
        }
        let Some(library) = self
            .browser_owned(owner)
            .map(|browser| Arc::clone(&browser.library))
        else {
            return;
        };
        let task = self.background.run(
            HOME_CATALOG_TASK,
            move || fetch_catalog(&*library),
            move |shell: &mut Shell, result, _tx| {
                let Some(browser) = shell.browser_owned_mut(owner) else {
                    return Change::Silent;
                };
                browser.home.finish_catalog(result);
                Change::Visible
            },
        );
        if let Some(browser) = self.browser_owned_mut(owner) {
            browser.home.catalog_loading = match task {
                Ok(task) => Some(task),
                Err(error) => {
                    tracing::warn!(%error, "could not schedule the catalog load for home");
                    None
                }
            };
        }
    }

    pub(super) fn start_fallback_mixes(&mut self, owner: PageId) {
        let sources = self
            .browser_owned(owner)
            .filter(|browser| browser.home.local.needs_fallback())
            .map(|browser| browser.home.fallback_sources.clone())
            .filter(|sources| !sources.is_empty());
        if let Some(sources) = sources {
            self.start_mix_loads(owner, sources);
        }
    }

    fn start_mix_loads(&mut self, owner: PageId, sources: Vec<MixSource>) {
        let should_load = self
            .browser_owned_mut(owner)
            .is_some_and(|browser| browser.home.start_mixes(sources.clone()));
        if !should_load {
            return;
        }
        let Some(library) = self
            .browser_owned(owner)
            .map(|browser| Arc::clone(&browser.library))
        else {
            return;
        };
        let mut tasks = Vec::new();
        for source in sources {
            let work_library = Arc::clone(&library);
            let task = self.background.run(
                HOME_MIX_TASK,
                move || fetch_mix(&*work_library, source),
                move |shell: &mut Shell, result, _tx| {
                    let Some(browser) = shell.browser_owned_mut(owner) else {
                        return Change::Silent;
                    };
                    browser.home.finish_mix(result);
                    Change::Visible
                },
            );
            match task {
                Ok(task) => tasks.push(task),
                Err(error) => {
                    tracing::warn!(%error, "could not schedule a mix load for home");
                }
            }
        }
        if let Some(browser) = self.browser_owned_mut(owner) {
            browser.home.mix_loading = tasks;
        }
    }

    pub(super) fn play_featured(&mut self, shuffled: bool) {
        let Some((owner, album_id, library)) = self.browser().and_then(|browser| {
            browser.player.as_ref()?;
            let album = browser.home.featured.as_ref()?;
            Some((browser.id, album.id.clone(), Arc::clone(&browser.library)))
        }) else {
            return;
        };
        let task = self.background.run(
            HOME_PLAY_TASK,
            move || library.album(&album_id).map(|detail| detail.tracks),
            move |shell: &mut Shell, result, _tx| {
                if shell.browser_owned(owner).is_none() {
                    return Change::Silent;
                }
                match result {
                    Ok(tracks) if shuffled => shell.shuffle_tracks(tracks),
                    Ok(tracks) => shell.play_tracks(tracks, ZERO_START),
                    Err(error) => {
                        tracing::warn!(%error, "could not load the featured album's tracks");
                    }
                }
                Change::Visible
            },
        );
        match task {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.home.playing = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule loading the featured album's tracks");
            }
        }
    }

    pub(super) fn play_mix(&mut self, position: usize) {
        let tracks = self.browser().and_then(|browser| {
            browser.player.as_ref()?;
            browser
                .home
                .cards()
                .nth(position)
                .map(|card| card.tracks.clone())
        });
        if let Some(tracks) = tracks {
            self.play_tracks(tracks, ZERO_START);
        }
    }

    pub(super) fn page_home_row(&mut self, home_row: HomeRow, direction: Direction, tx: &mut Tx) {
        let Some(metrics) = self
            .browser_mut()
            .and_then(|browser| browser.home.row_metrics.get_mut(home_row.index()))
        else {
            return;
        };
        page_row(direction, home_row, metrics, tx);
    }

    pub(super) fn see_all_home(&mut self, target: SeeAll, tx: &mut Tx) {
        match target {
            SeeAll::Favorites => self.show_view(LibraryView::Favorites, tx),
            SeeAll::Albums(sort) => {
                self.show_view(LibraryView::Albums, tx);
                self.sort_albums_from_home(sort, tx);
            }
        }
    }

    fn sort_albums_from_home(&mut self, sort: AlbumSort, tx: &mut Tx) {
        let wanted = AlbumListType::from(sort);
        let Some((owner, page_id, scroll)) = self.browser().and_then(|browser| {
            let page = browser.view_page(LibraryView::Albums)?;
            Some((browser.id, page.id, page.scroll.clone()))
        }) else {
            return;
        };
        let changed = self.browser_mut().and_then(|browser| {
            let list = browser.album_list_mut(AlbumSlot::View(LibraryView::Albums), page_id)?;
            if list.list == wanted {
                return Some(false);
            }
            list.sort(sort);
            Some(true)
        });
        if changed != Some(true) {
            return;
        }
        if let Some(browser) = self.browser_mut() {
            browser.sync_decades();
        }
        scroll.reset(tx);
        self.change_settings(|settings| settings.album_sort = sort);
        self.start_album_load(owner, AlbumSlot::View(LibraryView::Albums), page_id);
    }
}
