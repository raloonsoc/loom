use std::sync::Arc;

use gpui_kit::{AppContext, Context, Window};
use loom_domain::{AlbumId, ArtistId, PlaylistId};

use super::album_detail::AlbumPage;
use super::album_filter::AlbumFilter;
use super::album_grid::{AlbumGrid, OpenAlbum};
use super::album_tile::OpenArtist;
use super::artist_page::ArtistPage;
use super::library::LibraryContent;
use super::player_bar::PlayerBar;
use super::playlist_page::PlaylistPage;
use super::playlists::PlaylistEvent;
use super::sidebar::LibraryView;
use super::{AppShell, Screen};

impl AppShell {
    pub(super) fn open_playlist(
        &mut self,
        id: PlaylistId,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.show_view(LibraryView::Playlists, cx);
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        let (library, covers, custom_covers, player, playlists, menu, sidebar_shelf) = (
            Arc::clone(&browser.library),
            browser.covers.clone(),
            browser.custom_covers.clone(),
            browser.player_bar.clone(),
            browser.playlists.clone(),
            browser.action_menu.clone(),
            browser.shelf.clone(),
        );
        sidebar_shelf.update(cx, |shelf, cx| shelf.select(Some(id.clone()), cx));
        let page = cx.new(|cx| {
            PlaylistPage::new(id, library, covers, player, playlists, menu, cx)
                .with_custom_covers(custom_covers, cx)
        });
        let subscriptions = [
            cx.observe(&page, |_, _, cx| cx.notify()),
            cx.subscribe_in(&page, window, |shell, _, OpenArtist(id), window, cx| {
                shell.open_artist(id.clone(), window, cx);
            }),
        ];
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        browser.playlist = Some((page, subscriptions));
        cx.notify();
    }

    pub(super) fn handle_playlist_event(
        &mut self,
        event: &PlaylistEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PlaylistEvent::Created(id) => self.open_playlist(id.clone(), window, cx),
            PlaylistEvent::Deleted(id) if self.open_playlist_id(cx).as_ref() == Some(id) => {
                self.show_view(LibraryView::Albums, cx);
            }
            PlaylistEvent::Changed(id) | PlaylistEvent::Failed(id) => {
                self.refresh_open_playlist(id, cx);
            }
            PlaylistEvent::Deleted(_) => {}
        }
    }

    fn open_playlist_id(&self, cx: &Context<Self>) -> Option<PlaylistId> {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return None;
        };
        browser
            .playlist
            .as_ref()
            .map(|(page, _)| page.read(cx).id().clone())
    }

    fn refresh_open_playlist(&self, id: &PlaylistId, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return;
        };
        let Some((page, _)) = &browser.playlist else {
            return;
        };
        if page.read(cx).id() == id {
            page.update(cx, PlaylistPage::reload);
        }
    }

    pub(super) fn close_playlist(&mut self, cx: &mut Context<Self>) {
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
        browser.shelf.update(cx, |shelf, cx| shelf.select(None, cx));
        cx.notify();
    }

    pub(super) fn open_album(&mut self, id: AlbumId, window: &mut Window, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        let (library, covers, favorites, player, menu) = (
            Arc::clone(&browser.library),
            browser.covers.clone(),
            browser.annotations.clone(),
            browser.player_bar.clone(),
            browser.action_menu.clone(),
        );
        let page = cx.new(|cx| {
            AlbumPage::new(id, &library, covers, favorites, player, window, cx).with_menu(menu)
        });
        let subscriptions = [
            cx.observe(&page, |_, _, cx| cx.notify()),
            cx.subscribe_in(&page, window, |shell, _, OpenArtist(id), window, cx| {
                shell.open_artist(id.clone(), window, cx);
            }),
        ];
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        browser.album = Some((page, subscriptions));
        cx.notify();
    }

    pub(super) fn open_artist(&mut self, id: ArtistId, window: &Window, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        let (library, covers, annotations, player, menu, mix) = (
            Arc::clone(&browser.library),
            browser.covers.clone(),
            browser.annotations.clone(),
            browser.player_bar.clone(),
            browser.action_menu.clone(),
            browser.mix.clone(),
        );
        let page = cx.new(|cx| {
            ArtistPage::new(id, library, covers, annotations, player, Some(menu), cx).with_mix(mix)
        });
        let subscriptions = [
            cx.observe(&page, |_, _, cx| cx.notify()),
            cx.subscribe_in(&page, window, |shell, _, OpenAlbum(id), window, cx| {
                shell.open_album(id.clone(), window, cx);
            }),
            cx.subscribe_in(&page, window, |shell, _, OpenArtist(id), window, cx| {
                shell.open_artist(id.clone(), window, cx);
            }),
        ];
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        browser.album = None;
        browser.artist = Some((page, subscriptions));
        cx.notify();
    }

    pub(super) fn open_album_filter(
        &mut self,
        filter: AlbumFilter,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        let (library, covers, player, menu, settings) = (
            Arc::clone(&browser.library),
            browser.covers.clone(),
            browser.player_bar.clone(),
            browser.action_menu.clone(),
            self.settings,
        );
        let grid =
            cx.new(|cx| AlbumGrid::filtered(filter, library, covers, player, menu, settings, cx));
        let subscriptions = [
            cx.observe(&grid, |_, _, cx| cx.notify()),
            cx.subscribe_in(&grid, window, |shell, _, OpenAlbum(id), window, cx| {
                shell.open_album(id.clone(), window, cx);
            }),
            cx.subscribe_in(&grid, window, |shell, _, OpenArtist(id), window, cx| {
                shell.open_artist(id.clone(), window, cx);
            }),
        ];
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        browser.album = None;
        browser.artist = None;
        browser.filtered = Some((grid, subscriptions));
        cx.notify();
    }

    pub(super) fn collapse_now_playing(&self, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return;
        };
        if let Some(bar) = &browser.player_bar {
            bar.update(cx, PlayerBar::collapse);
        }
    }

    pub(super) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return;
        };
        let input = browser.search.read(cx).input.clone();
        self.show_view(LibraryView::Search, cx);
        input.update(cx, |input, cx| input.focus(window, cx));
    }

    pub(super) fn move_search_highlight(&self, step: isize, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return;
        };
        browser
            .search
            .update(cx, |search, cx| search.move_highlight(step, cx));
    }

    pub(super) fn close_detail(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub(super) fn close_details(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
