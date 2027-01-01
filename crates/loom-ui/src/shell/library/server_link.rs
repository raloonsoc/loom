use std::sync::Arc;
use std::time::{Duration, SystemTime};

use loom_subsonic::SubsonicError;

use super::{AlbumLoad, AlbumSlot, Browser, PageId};
use crate::background::Change;
use crate::shell::screen::Screen;
use crate::shell::sidebar::LibraryView;
use crate::shell::{LibraryContent, Shell};
use crate::{ConnectError, ServerLink};

pub(in crate::shell) const REACH_TASK: &str = "loom-reach-server";
pub(in crate::shell) const REACH_INTERVAL: Duration = Duration::from_secs(10);
pub(in crate::shell) const KEPT_LIBRARY_NOTICE: &str =
    "The server didn't answer. This is your library as it was the last time.";

impl Browser {
    fn shows_albums(&self) -> bool {
        self.view_page(LibraryView::Albums)
            .and_then(|page| page.albums.as_ref())
            .is_some_and(|list| list.load == AlbumLoad::Complete)
    }

    fn give_up_what_is_missing(&mut self) {
        self.home.give_up();
        self.artists.fail();
        self.genres.fail();
    }
}

impl Shell {
    pub(super) fn load_from_server(&mut self, owner: PageId, now: SystemTime) {
        let Some(browser) = self.browser_owned(owner) else {
            return;
        };
        let restored = browser.shows_albums();
        if let Some(page) = browser.view_page(LibraryView::Albums).map(|page| page.id) {
            let slot = AlbumSlot::View(LibraryView::Albums);
            if restored {
                self.refresh_album_list(owner, slot, page);
            } else {
                self.start_album_load(owner, slot, page);
            }
        }
        self.load_genres();
        self.load_artists();
        self.load_library_scan();
        self.reload_playlists();
        self.load_music_folders();
        self.load_library_extras();
        self.start_library_refresh(owner);
        self.start_queue_sync(owner);
        self.load_home_if_shown(now);
    }

    pub(in crate::shell) fn reach_server_now(&mut self) {
        if let Some(owner) = self.browser().map(|browser| browser.id) {
            self.reach_server(owner, Duration::ZERO);
        }
    }

    pub(super) fn reach_server(&mut self, owner: PageId, delay: Duration) {
        let Some(library) = self
            .browser_owned(owner)
            .map(|browser| Arc::clone(&browser.library))
        else {
            return;
        };
        let scheduled = self.background.run_after(
            REACH_TASK,
            delay,
            move || library.reach(),
            move |shell, result, tx| shell.finish_reach(owner, result, tx.wall_time()),
        );
        match scheduled {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.reach_task = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not start connecting to the server"),
        }
    }

    fn finish_reach(
        &mut self,
        owner: PageId,
        result: Result<(), SubsonicError>,
        now: SystemTime,
    ) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        let Err(error) = result else {
            browser.link = ServerLink::Connected;
            browser.covers.retry_failed();
            tracing::info!("saved server connected");
            self.load_from_server(owner, now);
            return Change::Visible;
        };
        tracing::warn!(%error, "the saved server could not be reached");
        let error = ConnectError::from(error);
        if !error.may_pass() || !browser.shows_albums() {
            if let Screen::Library { content, .. } = &mut self.screen {
                *content = LibraryContent::Failed(error);
            }
            return Change::Visible;
        }
        let first = browser.link != ServerLink::Unreachable;
        browser.link = ServerLink::Unreachable;
        if first {
            browser.give_up_what_is_missing();
            self.show_notice(KEPT_LIBRARY_NOTICE);
        }
        self.reach_server(owner, REACH_INTERVAL);
        if first {
            Change::Visible
        } else {
            Change::Silent
        }
    }
}
