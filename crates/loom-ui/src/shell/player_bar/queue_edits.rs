use loom_audio::Command;
use loom_domain::{PlaybackState, QueuePlacement, Track, TrackId};

use super::{Player, Shell};

impl Player {
    pub(super) fn play_next(&mut self, tracks: Vec<Track>) {
        self.insert(tracks, QueuePlacement::Next);
    }

    pub(super) fn add_to_queue(&mut self, tracks: Vec<Track>) {
        self.insert(tracks, QueuePlacement::Last);
    }

    fn insert(&mut self, tracks: Vec<Track>, placement: QueuePlacement) {
        if tracks.is_empty() {
            return;
        }
        if self.state == PlaybackState::Stopped {
            self.play(tracks, 0);
            return;
        }
        self.tracks
            .extend(tracks.iter().map(|track| (track.id.clone(), track.clone())));
        self.send(Command::Insert { tracks, placement });
    }

    pub(super) fn jump_to(&mut self, track: TrackId) {
        self.request_track(Some(track.clone()));
        self.send(Command::JumpTo(track));
    }
}

impl Shell {
    pub fn play_next(&mut self, tracks: Vec<Track>) {
        if let Some(player) = self.player_mut() {
            player.play_next(tracks);
        }
    }

    pub fn add_to_queue(&mut self, tracks: Vec<Track>) {
        if let Some(player) = self.player_mut() {
            player.add_to_queue(tracks);
        }
    }

    pub(super) fn jump_to(&mut self, track: TrackId) {
        if let Some(player) = self.player_mut() {
            player.jump_to(track);
        }
    }
}
