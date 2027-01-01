use std::sync::Arc;
use std::time::{Duration, SystemTime};

use rune::ImageCache;

use super::super::screen::Page;
use super::super::{LibraryContent, Screen, Shell};
use super::Browser;
use crate::{CoverRejected, CustomCovers, PlaylistCovers, ServerLink, Session};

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
    shell.close_sort_menu();
    shell.close_action_menu();
    shell.screen = Screen::Library {
        server,
        page,
        content: LibraryContent::Ready(Box::new(browser)),
    };
    let Some((owner, link)) = shell.browser().map(|browser| (browser.id, browser.link)) else {
        return;
    };
    shell.read_known_pages(owner);
    shell.connect_media();
    match link {
        ServerLink::Connected => shell.load_from_server(owner, now),
        ServerLink::Connecting | ServerLink::Unreachable => {
            shell.reach_server(owner, Duration::ZERO);
        }
    }
    shell.start_player_listener(owner);
}
