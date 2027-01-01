mod album_filter;
mod album_list;
mod browse;
mod caption;
mod extras;
mod home;
mod pages;
mod render;
mod restore;
mod server_link;
#[cfg(test)]
mod tests;
mod wiring;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use jiff::tz::TimeZone;
use loom_domain::{AlbumLayout, AlbumSort, Settings};
use loom_subsonic::AlbumListType;
use rune::ImageCache;

pub(crate) use super::LibraryContent;
use super::album_page::AlbumPage;
use super::annotation_sync::AnnotationSync;
use super::artist_grid::ArtistGrid;
use super::artist_page::ArtistPage;
use super::command_palette::CommandPalette;
use super::favorites::FavoritesView;
use super::instant_mix::InstantMix;
use super::known_pages::KnownPages;
use super::library_scan::LibraryScan;
use super::music_folders::MusicFolders;
use super::page_scroll::PageScroll;
use super::player_bar::Player;
use super::playlist_page::PlaylistPage;
use super::playlist_shelf::PlaylistShelf;
use super::playlists::Playlists;
use super::saves::Saves;
use super::screen::Page;
use super::scrobble_sync::ScrobbleSync;
use super::sidebar::LibraryView;
use super::{Screen, Shell};
use crate::CoverCache;
use crate::KeptLibrary;
use crate::PlaylistSorts;
use crate::ServerLink;
use crate::background::{Background, Task};
use crate::{ListeningHistory, LyricsIndex, MusicLibrary, SettingsStore};

pub use album_filter::AlbumFilter;
pub(crate) use album_list::AlbumSlot;
pub use album_list::{AlbumList, AlbumLoad};
pub(super) use caption::home_caption;
pub use extras::LibraryExtras;
#[cfg(test)]
pub(super) use render::PAGE_AREA_KEY;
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

    fn scoped(next: &mut u64) -> Self {
        *next += 1;
        Self(*next)
    }

    pub(crate) const fn value(self) -> u64 {
        self.0
    }
}

fn page_scroll(page: PageId) -> PageScroll {
    PageScroll::new(format!("{SCROLL_KEY_PREFIX}{}", page.value()))
}

pub struct ViewPage {
    pub id: PageId,
    pub scroll: PageScroll,
    pub albums: Option<AlbumList>,
}

pub struct FilteredPage {
    pub id: PageId,
    pub filter: AlbumFilter,
    pub title: String,
    pub scroll: PageScroll,
    pub albums: AlbumList,
    pub layout: AlbumLayout,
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

pub(in crate::shell) struct ViewPages {
    pages: BTreeMap<LibraryView, ViewPage>,
}

impl ViewPages {
    fn new(sort: AlbumSort, next_page: &mut u64) -> Self {
        let pages = LibraryView::ALL
            .into_iter()
            .map(|view| {
                let id = PageId::scoped(next_page);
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

    pub(in crate::shell) fn get(&self, view: LibraryView) -> Option<&ViewPage> {
        self.pages.get(&view)
    }

    fn get_mut(&mut self, view: LibraryView) -> Option<&mut ViewPage> {
        self.pages.get_mut(&view)
    }
}

pub struct Browser {
    pub(crate) id: PageId,
    pub library: Arc<dyn MusicLibrary>,
    pub covers: CoverCache<Shell>,
    pub(super) player: Option<Player>,
    pub(crate) menu_playback_task: Option<Task>,
    pub(super) annotations: AnnotationSync,
    pub(super) scrobbles: ScrobbleSync,
    pub(super) history: Arc<dyn ListeningHistory>,
    pub(super) confirming_history_deletion: bool,
    pub lyrics: Arc<dyn LyricsIndex>,
    pub(super) playlists: Playlists,
    pub(super) playlist_sorts: Arc<dyn PlaylistSorts>,
    pub(super) playlist_shelf: PlaylistShelf,
    next_page: u64,
    pub home_caption: Option<String>,
    pub home: home::Home,
    pub(crate) album: Option<AlbumPage>,
    pub(crate) artist: Option<ArtistPage>,
    pub(crate) filtered: Option<FilteredPage>,
    pub(crate) playlist: Option<PlaylistPage>,
    pub scan: LibraryScan,
    pub folders: MusicFolders,
    pub extras: LibraryExtras,
    pub(crate) favorites: FavoritesView,
    pub(crate) palette: CommandPalette,
    pub(crate) mix: InstantMix,
    pub(super) genres: browse::Genres,
    pub(super) artists: ArtistGrid,
    decades: browse::Decades,
    pub(in crate::shell) views: ViewPages,
    refresh_task: Option<Task>,
    pub(in crate::shell) kept: KeptLibrary,
    pub(in crate::shell) known: KnownPages,
    pub(in crate::shell) known_task: Option<Task>,
    pub(in crate::shell) link: ServerLink,
    reach_task: Option<Task>,
}

impl Browser {
    pub(super) fn new(
        session: crate::Session,
        settings: Settings,
        store: Arc<dyn SettingsStore>,
        saves: Saves,
        now: SystemTime,
        background: Background<Shell>,
    ) -> Self {
        let crate::Session {
            server,
            library,
            playback,
            backlog,
            history,
            lyrics,
            playlist_covers: _,
            playlist_sorts,
            kept,
            covers: kept_covers,
            copy,
            link,
        } = session;
        let sort = settings.album_sort;
        let mut next_page = 0;
        let views = ViewPages::new(sort, &mut next_page);
        let id = PageId::browser();
        let scrobbles = ScrobbleSync::new(Arc::clone(&library), backlog, id, background.clone());
        let player = playback.map(|playback| {
            Player::new(
                playback,
                settings,
                Arc::clone(&library),
                background.clone(),
                saves.clone(),
                id,
                Arc::clone(&history),
            )
        });
        let covers = CoverCache::new(
            Arc::clone(&library),
            kept_covers,
            Arc::new(ImageCache::new(Arc::new(|| {}))),
            background.clone(),
            |shell: &mut Shell| Some(&mut shell.browser_mut()?.covers),
        );
        let mut browser = Self {
            id,
            covers,
            player,
            menu_playback_task: None,
            annotations: AnnotationSync::default(),
            scrobbles,
            history,
            confirming_history_deletion: false,
            lyrics,
            playlists: Playlists::new(),
            playlist_sorts,
            playlist_shelf: PlaylistShelf::new(),
            next_page,
            home_caption: home_caption(now, TimeZone::system()),
            home: home::Home::new(server.id.clone(), now, id, background),
            views,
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
            favorites: FavoritesView::new(),
            palette: CommandPalette::default(),
            mix: InstantMix::default(),
            genres: browse::Genres::default(),
            artists: ArtistGrid::default(),
            decades: browse::Decades::default(),
            refresh_task: None,
            kept,
            known: KnownPages::default(),
            known_task: None,
            link,
            reach_task: None,
            library,
        };
        browser.restore(copy);
        browser.sync_decades();
        browser
    }

    fn album_scroll(&self, slot: AlbumSlot, page: PageId) -> Option<&PageScroll> {
        match slot {
            AlbumSlot::View(view) => self
                .views
                .get(view)
                .filter(|shown| shown.id == page)
                .map(|shown| &shown.scroll),
            AlbumSlot::Filtered => self
                .filtered
                .as_ref()
                .filter(|shown| shown.id == page)
                .map(|shown| &shown.scroll),
        }
    }

    pub(crate) fn view_page(&self, view: LibraryView) -> Option<&ViewPage> {
        self.views.get(view)
    }

    pub(super) fn sheet(&self) -> super::player_bar::Sheet {
        self.player
            .as_ref()
            .map_or(super::player_bar::Sheet::Closed, |player| player.sheet)
    }

    pub(super) fn new_page(&mut self) -> (PageId, PageScroll) {
        let id = PageId::scoped(&mut self.next_page);
        (id, page_scroll(id))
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
            Page::Settings(_) => None,
        }
    }

    pub(crate) fn replace_refresh_task(&mut self, owner: PageId, task: Task) {
        if let Some(browser) = self.browser_owned_mut(owner) {
            browser.refresh_task = Some(task);
        }
    }
}
