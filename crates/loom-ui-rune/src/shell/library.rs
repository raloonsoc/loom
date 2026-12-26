mod album_filter;
mod album_list;
mod caption;
mod extras;
mod pages;
mod render;
#[cfg(test)]
mod tests;
mod wiring;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use jiff::tz::TimeZone;
use loom_domain::{Album, AlbumId, AlbumSort, ArtistId, PlaylistId, Settings};
use loom_subsonic::AlbumListType;

pub(crate) use super::LibraryContent;
use super::library_scan::LibraryScan;
use super::music_folders::MusicFolders;
use super::page_scroll::PageScroll;
use super::saves::Saves;
use super::screen::Page;
use super::settings::SettingsSection;
use super::sidebar::LibraryView;
use super::{Screen, Shell};
use crate::background::Task;
use crate::{LyricsIndex, MusicLibrary, Playback, PlaylistCovers, ScrobbleBacklog, SettingsStore};

pub use album_filter::AlbumFilter;
pub(crate) use album_list::AlbumSlot;
pub use album_list::{AlbumList, AlbumLoad};
pub(super) use caption::home_caption;
pub use extras::LibraryExtras;
pub(super) use render::render;
pub(crate) use wiring::open_session;

pub(crate) const PAGE_LAYER_ID: &str = "page-layer";
const SCROLL_KEY_PREFIX: &str = "page-scroll-";

static NEXT_BROWSER_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PageId(u64);

impl PageId {
    fn browser() -> Self {
        Self(NEXT_BROWSER_ID.fetch_add(1, Ordering::Relaxed))
    }

    pub(crate) const fn value(self) -> u64 {
        self.0
    }
}

pub(crate) fn page_scroll(page: PageId) -> PageScroll {
    PageScroll::new(format!("{SCROLL_KEY_PREFIX}{}", page.value()))
}

pub struct ViewPage {
    pub id: PageId,
    pub scroll: PageScroll,
    pub albums: Option<AlbumList>,
}

pub struct SettingsPage {
    pub id: PageId,
    pub section: SettingsSection,
    pub scroll: PageScroll,
}

impl SettingsPage {
    fn new(section: SettingsSection, id: PageId, scroll: PageScroll) -> Self {
        Self {
            id,
            section,
            scroll,
        }
    }
}

pub struct AlbumPage {
    pub id: PageId,
    pub album: AlbumId,
    pub title: String,
    pub scroll: PageScroll,
}

pub struct ArtistPage {
    pub id: PageId,
    pub artist: ArtistId,
    pub title: String,
    pub scroll: PageScroll,
}

pub struct FilteredPage {
    pub id: PageId,
    pub filter: AlbumFilter,
    pub title: String,
    pub scroll: PageScroll,
    pub albums: AlbumList,
}

pub struct PlaylistPage {
    pub id: PageId,
    pub playlist: PlaylistId,
    pub title: String,
    pub scroll: PageScroll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShownPage {
    Album(PageId),
    Artist(PageId),
    Filtered(PageId),
    Playlist(PageId),
    View(LibraryView, PageId),
}

impl ShownPage {
    pub(crate) const fn id(self) -> PageId {
        match self {
            Self::Album(id)
            | Self::Artist(id)
            | Self::Filtered(id)
            | Self::Playlist(id)
            | Self::View(_, id) => id,
        }
    }
}

struct ViewPages {
    pages: BTreeMap<LibraryView, ViewPage>,
}

impl ViewPages {
    fn new(sort: AlbumSort, next_page: &mut u64) -> Self {
        let mut allocate = || {
            let id = PageId(*next_page);
            *next_page = next_page.saturating_add(1);
            id
        };
        let pages = LibraryView::PAGES
            .into_iter()
            .map(|view| {
                let id = allocate();
                let albums = (view == LibraryView::Albums)
                    .then(|| AlbumList::new(AlbumListType::from(sort)));
                (
                    view,
                    ViewPage {
                        id,
                        scroll: page_scroll(id),
                        albums,
                    },
                )
            })
            .collect();
        Self { pages }
    }

    fn get(&self, view: LibraryView) -> Option<&ViewPage> {
        self.pages.get(&view)
    }

    fn get_mut(&mut self, view: LibraryView) -> Option<&mut ViewPage> {
        self.pages.get_mut(&view)
    }
}

pub struct Browser {
    pub(crate) id: PageId,
    pub library: Arc<dyn MusicLibrary>,
    pub playback: Option<Playback>,
    pub backlog: Arc<dyn ScrobbleBacklog>,
    pub lyrics: Arc<dyn LyricsIndex>,
    pub playlist_covers: Arc<dyn PlaylistCovers>,
    pub home_caption: Option<String>,
    pub(crate) album: Option<AlbumPage>,
    pub(crate) artist: Option<ArtistPage>,
    pub(crate) filtered: Option<FilteredPage>,
    pub(crate) playlist: Option<PlaylistPage>,
    pub scan: LibraryScan,
    pub folders: MusicFolders,
    pub extras: LibraryExtras,
    views: ViewPages,
    settings: SettingsPage,
    next_page: u64,
    refresh_task: Option<Task>,
}

impl Browser {
    pub(super) fn new(
        session: crate::Session,
        settings: Settings,
        store: Arc<dyn SettingsStore>,
        saves: Saves,
        page: Page,
        now: SystemTime,
    ) -> Self {
        let crate::Session {
            server,
            library,
            playback,
            backlog,
            lyrics,
            playlist_covers,
        } = session;
        let settings_section = match page {
            Page::Settings(section) => section,
            Page::Library(_) => SettingsSection::default(),
        };
        let sort = settings.album_sort;
        let mut next_page = 0;
        let views = ViewPages::new(sort, &mut next_page);
        let settings_id = PageId(next_page);
        let settings_scroll = page_scroll(settings_id);
        next_page = next_page.saturating_add(1);
        Self {
            id: PageId::browser(),
            playback,
            backlog,
            lyrics,
            playlist_covers,
            home_caption: home_caption(now, TimeZone::system()),
            views,
            settings: SettingsPage::new(settings_section, settings_id, settings_scroll),
            next_page,
            album: None,
            artist: None,
            filtered: None,
            playlist: None,
            scan: LibraryScan::new(),
            folders: MusicFolders::new(
                Arc::clone(&library),
                store,
                saves,
                server.id,
                server.music_folder,
            ),
            extras: LibraryExtras::new(),
            refresh_task: None,
            library,
        }
    }

    pub(crate) fn open_settings(&mut self, section: SettingsSection) {
        let (id, scroll) = self.new_page();
        self.settings = SettingsPage::new(section, id, scroll);
    }

    pub(crate) fn new_page(&mut self) -> (PageId, PageScroll) {
        let id = PageId(self.next_page);
        self.next_page = self.next_page.saturating_add(1);
        (id, page_scroll(id))
    }

    pub(crate) fn view_page(&self, view: LibraryView) -> Option<&ViewPage> {
        self.views.get(view)
    }

    pub(crate) fn settings_page(&self) -> &SettingsPage {
        &self.settings
    }

    pub(crate) fn shown(&self, view: LibraryView) -> Option<ShownPage> {
        if let Some(album) = &self.album {
            return Some(ShownPage::Album(album.id));
        }
        if let Some(artist) = &self.artist {
            return Some(ShownPage::Artist(artist.id));
        }
        if let Some(filtered) = &self.filtered {
            return Some(ShownPage::Filtered(filtered.id));
        }
        if view == LibraryView::Playlists {
            return self
                .playlist
                .as_ref()
                .map(|page| ShownPage::Playlist(page.id));
        }
        self.views
            .get(view)
            .map(|page| ShownPage::View(view, page.id))
    }

    pub(crate) fn album_list(&self, slot: AlbumSlot, page: PageId) -> Option<&AlbumList> {
        match slot {
            AlbumSlot::View(view) => {
                let view_page = self.views.get(view)?;
                (view_page.id == page)
                    .then_some(view_page.albums.as_ref())
                    .flatten()
            }
            AlbumSlot::Filtered => {
                let filtered = self.filtered.as_ref()?;
                (filtered.id == page).then_some(&filtered.albums)
            }
        }
    }

    pub(crate) fn album_list_mut(
        &mut self,
        slot: AlbumSlot,
        page: PageId,
    ) -> Option<&mut AlbumList> {
        match slot {
            AlbumSlot::View(view) => {
                let view_page = self.views.get_mut(view)?;
                (view_page.id == page)
                    .then_some(view_page.albums.as_mut())
                    .flatten()
            }
            AlbumSlot::Filtered => {
                let filtered = self.filtered.as_mut()?;
                (filtered.id == page).then_some(&mut filtered.albums)
            }
        }
    }

    pub(crate) fn album_title(&self, id: &AlbumId) -> String {
        let from_list = |list: &AlbumList| -> Option<Album> {
            list.albums.iter().find(|album| &album.id == id).cloned()
        };
        let listed = self
            .filtered
            .as_ref()
            .and_then(|page| from_list(&page.albums))
            .or_else(|| {
                self.views
                    .get(LibraryView::Albums)
                    .and_then(|page| page.albums.as_ref())
                    .and_then(from_list)
            });
        listed.map_or_else(|| id.as_ref().to_owned(), |album| album.name)
    }
}

impl Shell {
    pub(crate) fn browser(&self) -> Option<&Browser> {
        match &self.screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => Some(browser),
            Screen::Library { .. } | Screen::Connect(_) => None,
        }
    }

    pub(crate) fn browser_mut(&mut self) -> Option<&mut Browser> {
        match &mut self.screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => Some(browser),
            Screen::Library { .. } | Screen::Connect(_) => None,
        }
    }

    pub(crate) fn browser_owned(&self, owner: PageId) -> Option<&Browser> {
        self.browser().filter(|browser| browser.id == owner)
    }

    pub(crate) fn browser_owned_mut(&mut self, owner: PageId) -> Option<&mut Browser> {
        self.browser_mut().filter(|browser| browser.id == owner)
    }

    pub(crate) fn album_list(
        &self,
        owner: PageId,
        slot: AlbumSlot,
        page: PageId,
    ) -> Option<&AlbumList> {
        self.browser_owned(owner)?.album_list(slot, page)
    }

    pub(crate) fn album_list_mut(
        &mut self,
        owner: PageId,
        slot: AlbumSlot,
        page: PageId,
    ) -> Option<&mut AlbumList> {
        self.browser_owned_mut(owner)?.album_list_mut(slot, page)
    }

    #[must_use]
    pub fn shown_page_id(&self) -> Option<PageId> {
        let Screen::Library {
            page,
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return None;
        };
        match *page {
            Page::Library(view) => browser.shown(view).map(ShownPage::id),
            Page::Settings(_) => Some(browser.settings.id),
        }
    }

    pub(crate) fn replace_refresh_task(&mut self, owner: PageId, task: Task) {
        if let Some(browser) = self.browser_owned_mut(owner) {
            browser.refresh_task = Some(task);
        }
    }
}
