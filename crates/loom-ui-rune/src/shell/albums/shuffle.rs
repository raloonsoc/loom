use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;

use loom_audio::Command;
use loom_domain::{ModeMemory, PlaybackQueue, ShuffleMode, ShuffleSeed};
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
                let Some(browser) = shell.browser_owned(owner) else {
                    return Change::Silent;
                };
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
                let Some(playback) = &browser.playback else {
                    return Change::Silent;
                };
                let Ok(mut queue) = PlaybackQueue::new(songs, 0) else {
                    return Change::Silent;
                };
                let settings = shell.settings;
                if settings.mode_memory == ModeMemory::Remember {
                    queue.set_repeat(settings.repeat);
                    if settings.shuffle == ShuffleMode::On {
                        queue.enable_shuffle(ShuffleSeed(RandomState::new().hash_one(())));
                    }
                }
                if let Err(error) = playback.control.send(Command::Play(queue)) {
                    tracing::warn!(%error, "could not play the shuffled library");
                }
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
