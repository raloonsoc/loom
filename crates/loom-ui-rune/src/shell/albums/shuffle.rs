use std::sync::Arc;

use loom_subsonic::{RandomSongFilter, SongCount};
use rune::{Cx, El, Tx};

use super::Shell;
use crate::background::Change;
use crate::{IconName, Palette, header_button};

const SHUFFLE_SIZE: u16 = 50;
const SHUFFLE_ID: &str = "shuffle-library";
const SHUFFLE_LABEL: &str = "Shuffle library";
const SHUFFLE_TASK: &str = "loom-shuffle-library";
const SHUFFLE_FAILED: &str = "Couldn't start the mix.";
const NO_LIBRARY_SONGS: &str = "The server has no songs to shuffle.";

pub(super) fn button(cx: &Cx<Shell>, palette: &Palette) -> El {
    header_button(
        SHUFFLE_ID,
        IconName::Shuffle,
        SHUFFLE_LABEL,
        palette,
        cx,
        |shell: &mut Shell, _: &mut Tx| shell.shuffle_library(),
    )
}

impl Shell {
    pub(in crate::shell) fn shuffle_library(&mut self) {
        let (Some(browser), Ok(count)) = (self.browser(), SongCount::new(SHUFFLE_SIZE)) else {
            return;
        };
        let owner = browser.id;
        let library = Arc::clone(&browser.library);
        let task = self.background.run(
            SHUFFLE_TASK,
            move || library.random_songs(&RandomSongFilter::default(), count),
            move |shell, result, _| {
                if shell.browser_owned(owner).is_none() {
                    return Change::Silent;
                }
                let songs = match result {
                    Ok(songs) if !songs.is_empty() => songs,
                    Ok(_) => {
                        shell.show_notice(NO_LIBRARY_SONGS);
                        return Change::Visible;
                    }
                    Err(error) => {
                        tracing::warn!(%error, "could not load songs to shuffle the library");
                        shell.show_notice(SHUFFLE_FAILED);
                        return Change::Visible;
                    }
                };
                shell.play_tracks(songs, 0);
                Change::Silent
            },
        );
        match task {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.shuffle_task = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule shuffling the library");
                self.show_notice(SHUFFLE_FAILED);
            }
        }
    }
}
