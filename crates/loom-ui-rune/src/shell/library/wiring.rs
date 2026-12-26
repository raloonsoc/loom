use std::sync::Arc;
use std::time::SystemTime;

use rune::ImageCache;

use super::super::screen::Page;
use super::super::sidebar::LibraryView;
use super::super::{LibraryContent, Screen, Shell};
use super::{AlbumSlot, Browser};
use crate::{CoverRejected, CustomCovers, PlaylistCovers, Session};

fn custom_covers_lens(shell: &mut Shell) -> Option<&mut CustomCovers<Shell>> {
    shell.custom_covers.as_mut()
}

fn cover_rejected(shell: &mut Shell, rejection: CoverRejected) {
    if let Some(covers) = &mut shell.custom_covers {
        covers.take_rejections().for_each(drop);
    }
    shell.show_notice(rejection.to_string());
}

impl Shell {
    fn install_custom_covers(&mut self, store: Arc<dyn PlaylistCovers>) {
        if let Some(covers) = &mut self.custom_covers {
            covers.switch_store(store);
            return;
        }
        let images = Arc::new(ImageCache::new(Arc::new(|| {})));
        self.custom_covers = Some(
            CustomCovers::new(store, images, self.background.clone(), custom_covers_lens)
                .with_rejection_handler(cover_rejected),
        );
    }
}

pub(crate) fn open_session(shell: &mut Shell, session: Session, page: Page, now: SystemTime) {
    let server = session.server.clone();
    let store = Arc::clone(&shell.settings_store);
    let saves = shell.saves.clone();
    let playlist_covers = Arc::clone(&session.playlist_covers);
    shell.install_custom_covers(playlist_covers);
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
    shell.load_artists();
    shell.load_library_scan();
    shell.reload_playlists();
    shell.load_music_folders();
    shell.load_library_extras();
    shell.connect_media();
    shell.start_library_refresh(owner);
    shell.start_queue_sync(owner);
    shell.load_home_if_shown(now);
    shell.start_player_listener(owner);
}
