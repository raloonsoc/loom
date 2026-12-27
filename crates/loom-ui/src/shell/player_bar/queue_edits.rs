use loom_audio::Command;
use loom_domain::{PlaybackState, QueueMove, QueuePlacement, Track, TrackId};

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

    fn move_upcoming(&self, from: usize, to: usize) {
        let Some(track) = self.upcoming.get(from).cloned() else {
            return;
        };
        self.send(Command::MoveUpcoming(QueueMove {
            track,
            played: self.played.len(),
            from,
            to,
        }));
    }

    pub(super) fn jump_to(&mut self, track: TrackId) {
        self.clear_stream_status();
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

    pub(super) fn move_upcoming(&mut self, from: usize, to: usize) {
        if let Some(player) = self.player_mut() {
            player.move_upcoming(from, to);
        }
    }
}
