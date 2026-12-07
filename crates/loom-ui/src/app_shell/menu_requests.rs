use gpui_kit::{Context, Entity, Window};
use loom_domain::ShareTarget;

use super::action_menu::{ActionMenu, MenuRequest, PlaylistEntry};
use super::library::LibraryContent;
use super::track_table::TableEdit;
use super::{AppShell, Screen};

impl AppShell {
    pub(super) fn handle_menu_request(
        &mut self,
        request: &MenuRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match request {
            MenuRequest::OpenAlbum(album) => self.open_album(album.clone(), window, cx),
            MenuRequest::OpenArtist(artist) => self.open_artist(artist.clone(), window, cx),
            MenuRequest::Remove(entry) => self.remove_playlist_entry(entry, cx),
            MenuRequest::Share(target) => self.share(target.clone(), cx),
        }
    }

    pub(super) fn action_menu(&self) -> Option<Entity<ActionMenu>> {
        match &self.screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => Some(browser.action_menu.clone()),
            Screen::Library { .. } | Screen::Connect(_) => None,
        }
    }

    pub(super) fn close_action_menu(&self, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return;
        };
        browser.action_menu.update(cx, ActionMenu::close);
    }

    fn share(&self, target: ShareTarget, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return;
        };
        browser
            .extras
            .shares
            .update(cx, |shares, cx| shares.create(target, cx));
    }

    fn remove_playlist_entry(&self, entry: &PlaylistEntry, cx: &mut Context<Self>) {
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
        if page.read(cx).id() != &entry.playlist {
            return;
        }
        page.update(cx, |page, cx| page.edit(TableEdit::Remove(entry.index), cx));
    }
}
