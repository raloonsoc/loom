use std::sync::Arc;

use super::KnownPages;
use crate::KeptLibrary;
use crate::background::Change;
use crate::shell::Shell;
use crate::shell::library::PageId;

const KNOWN_PAGES_TASK: &str = "loom-known-pages";

impl Shell {
    pub(in crate::shell) fn keep(
        &self,
        owner: PageId,
        write: impl FnOnce(&KeptLibrary) + Send + 'static,
    ) {
        if let Some(kept) = self
            .browser_owned(owner)
            .map(|browser| browser.kept.clone())
        {
            self.saves.push(move || write(&kept));
        }
    }

    pub(in crate::shell) fn read_known_pages(&mut self, owner: PageId) {
        let Some(browser) = self.browser_owned(owner) else {
            return;
        };
        let kept = browser.kept.clone();
        let sorts = Arc::clone(&browser.playlist_sorts);
        let folder = browser.folders.chosen.clone();
        let result = self.background.run(
            KNOWN_PAGES_TASK,
            move || KnownPages::read(&kept, folder, &*sorts),
            move |shell, known, _| shell.finish_known_pages(owner, known),
        );
        match result {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.known_task = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not read the songs of the last time"),
        }
    }

    fn finish_known_pages(&mut self, owner: PageId, known: KnownPages) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        browser.known_task = None;
        browser.known.add_older(known);
        let mosaics = browser
            .playlists
            .show_known_mosaics(&browser.known.playlists);
        self.start_known_mixes(owner);
        Change::of(&[mosaics, self.show_known_pages(owner)])
    }

    pub(in crate::shell) fn show_known_pages(&mut self, owner: PageId) -> Change {
        Change::of(&[
            self.show_known_album(owner),
            self.show_known_artist(owner),
            self.show_known_playlist(owner),
        ])
    }
}
