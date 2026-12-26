use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::sync::Arc;

use loom_audio::Command;
use loom_domain::{
    ModeMemory, PlaybackQueue, PlaybackState, QueuePlacement, ShuffleMode, ShuffleSeed, Track,
};

use super::Shell;

const FIRST_TRACK: usize = 0;

impl Shell {
    pub fn play_tracks(&mut self, tracks: Vec<Track>, start: usize) {
        let mut queue = match PlaybackQueue::new(tracks, start) {
            Ok(queue) => queue,
            Err(error) => {
                tracing::warn!(%error, "could not build the playback queue");
                return;
            }
        };
        if self.settings.mode_memory == ModeMemory::Remember {
            queue.set_repeat(self.settings.repeat);
            if self.settings.shuffle == ShuffleMode::On {
                queue.enable_shuffle(ShuffleSeed(RandomState::new().hash_one(())));
            }
        }
        if self.send_track_command(Command::Play(queue)) {
            self.set_track_playback_state(PlaybackState::Loading);
        }
    }

    pub fn play_tracks_shuffled(&mut self, tracks: Vec<Track>) {
        let Some(count) = u64::try_from(tracks.len()).ok().filter(|&count| count > 0) else {
            return;
        };
        let seed = ShuffleSeed(RandomState::new().hash_one(()));
        let start = usize::try_from(seed.0 % count).unwrap_or_default();
        let mut queue = match PlaybackQueue::new(tracks, start) {
            Ok(queue) => queue,
            Err(error) => {
                tracing::warn!(%error, "could not build the playback queue");
                return;
            }
        };
        queue.set_repeat(self.settings.repeat);
        queue.enable_shuffle(ShuffleSeed(RandomState::new().hash_one(())));
        if self.send_track_command(Command::Play(queue)) {
            self.set_track_playback_state(PlaybackState::Loading);
        }
    }

    pub fn play_tracks_next(&mut self, tracks: Vec<Track>) {
        self.insert_tracks(tracks, QueuePlacement::Next);
    }

    pub fn add_tracks_to_queue(&mut self, tracks: Vec<Track>) {
        self.insert_tracks(tracks, QueuePlacement::Last);
    }

    pub fn set_track_playback_state(&mut self, state: PlaybackState) {
        if let Some(browser) = self.browser_mut() {
            browser.playback_state = state;
        }
    }

    fn insert_tracks(&mut self, tracks: Vec<Track>, placement: QueuePlacement) {
        if tracks.is_empty() {
            return;
        }
        match self.browser().map(|browser| browser.playback_state) {
            Some(PlaybackState::Stopped) => self.play_tracks(tracks, FIRST_TRACK),
            Some(_) => {
                self.send_track_command(Command::Insert { tracks, placement });
            }
            None => {}
        }
    }

    fn send_track_command(&self, command: Command) -> bool {
        let Some(control) = self
            .browser()
            .and_then(|browser| browser.playback.as_ref())
            .map(|playback| Arc::clone(&playback.control))
        else {
            tracing::warn!("playback is unavailable");
            return false;
        };
        match control.send(command) {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(%error, "could not send the playback command");
                false
            }
        }
    }
}
