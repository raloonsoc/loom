use std::sync::Arc;
use std::time::SystemTime;

use super::super::screen::Page;
use super::super::sidebar::LibraryView;
use super::super::{LibraryContent, Screen, Shell};
use super::{AlbumSlot, Browser};
use crate::Session;

pub(crate) fn open_session(shell: &mut Shell, session: Session, page: Page, now: SystemTime) {
    let server = session.server.clone();
    let store = Arc::clone(&shell.settings_store);
    let saves = shell.saves.clone();
    let browser = Browser::new(
        session,
        shell.settings,
        store,
        saves,
        now,
        shell.background.clone(),
    );
    shell.close_album_sort_menu();
    shell.close_action_menu();
    shell.screen = Screen::Library {
        server,
        page,
        content: LibraryContent::Ready(Box::new(browser)),
    };
    let Some((owner, albums_page)) = shell.browser().map(|browser| {
        (
            browser.id,
            browser.view_page(LibraryView::Albums).map(|page| page.id),
        )
    }) else {
        return;
    };
    if let Some(page) = albums_page {
        shell.start_album_load(owner, AlbumSlot::View(LibraryView::Albums), page);
    }
    shell.load_genres();
    shell.load_library_scan();
    shell.reload_menu_playlists();
    shell.probe_menu_sharing();
    shell.load_music_folders();
    shell.load_library_extras();
    shell.start_library_refresh(owner);
    shell.load_home_if_shown(now);
}
