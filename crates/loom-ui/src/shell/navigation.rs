use loom_domain::{AlbumId, ArtistId, PlaylistId};
use loom_subsonic::AlbumListType;
use rune::Tx;

use super::Shell;
use super::album_page::AlbumPage;
use super::artist_page::ArtistPage;
use super::library::{AlbumFilter, AlbumList, AlbumSlot, FilteredPage, LibraryContent};
use super::page_picture::PagePicture;
use super::playlist_page::PlaylistPage;
use super::screen::Screen;
use super::sidebar::LibraryView;

impl Shell {
    pub fn open_playlist(&mut self, playlist: PlaylistId, tx: &mut Tx) {
        self.show_view(LibraryView::Playlists, tx);
        let now_playing = self.now_playing();
        let (owner, page_id) = {
            let Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } = &mut self.screen
            else {
                return;
            };
            let owner = browser.id;
            let (page_id, scroll) = browser.new_page();
            browser.playlist_shelf.selected = Some(playlist.clone());
            let mut page = PlaylistPage::new(page_id, playlist, scroll);
            page.set_now_playing(now_playing);
            browser.playlist = Some(page);
            (owner, page_id)
        };
        self.show_known_playlist(owner);
        self.start_playlist_load(owner, page_id);
    }

    pub fn open_album(&mut self, id: AlbumId) {
        self.close_sort_menu();
        let now_playing = self.now_playing();
        let (owner, page) = {
            let Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } = &mut self.screen
            else {
                return;
            };
            let (page, scroll) = browser.new_page();
            let owner = browser.id;
            let mut album = AlbumPage::new(
                page,
                id,
                scroll,
                PagePicture::new(owner, page, self.background.clone()),
            );
            album.set_now_playing(now_playing);
            browser.album = Some(album);
            (owner, page)
        };
        self.show_known_album(owner);
        self.start_album_detail_load(owner, page);
    }

    pub fn open_artist(&mut self, id: ArtistId) {
        self.close_sort_menu();
        let now_playing = self.now_playing();
        let (owner, page) = {
            let Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } = &mut self.screen
            else {
                return;
            };
            let (page, scroll) = browser.new_page();
            browser.album = None;
            let picture = PagePicture::new(browser.id, page, self.background.clone());
            let mut artist = ArtistPage::new(id, page, scroll, picture);
            artist.set_now_playing(now_playing);
            browser.artist = Some(artist);
            (browser.id, page)
        };
        self.show_known_artist(owner);
        self.load_artist(owner, page);
    }

    pub fn open_album_filter(&mut self, filter: AlbumFilter) {
        self.close_sort_menu();
        let (owner, page) = {
            let Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } = &mut self.screen
            else {
                return;
            };
            let owner = browser.id;
            let (page, scroll) = browser.new_page();
            let title = filter.title();
            let list = AlbumList::new(AlbumListType::from(&filter));
            browser.album = None;
            browser.artist = None;
            browser.filtered = Some(FilteredPage {
                id: page,
                filter,
                title,
                scroll,
                albums: list,
                layout: self.settings.album_layout,
            });
            (owner, page)
        };
        self.start_album_load(owner, AlbumSlot::Filtered, page);
    }

    pub fn close_detail(&mut self) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        if browser.album.take().is_none() && browser.artist.take().is_none() {
            browser.filtered = None;
        }
    }

    pub fn close_details(&mut self) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        browser.album = None;
        browser.artist = None;
        browser.filtered = None;
    }

    pub fn close_playlist(&mut self) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        if browser.playlist.take().is_none() {
            return;
        }
        browser.playlist_shelf.selected = None;
    }
}
