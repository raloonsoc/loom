use std::time::Duration;

use loom_audio::Command;
use loom_domain::{MediaControlRequest, PlaybackState, Track, TrackId};

use super::Player;
use crate::shell::Shell;
use crate::shell::media_bridge::MediaUpdate;

impl Player {
    pub(super) fn media_key(&self) -> (Option<TrackId>, PlaybackState) {
        (self.now.clone(), self.state)
    }

    pub(super) fn media_update(&self) -> Option<MediaUpdate> {
        self.current().map(|track| MediaUpdate {
            track: track.clone(),
            state: self.state,
            position: self.position,
        })
    }
}

impl Shell {
    pub(in crate::shell) fn handle_media_request(&mut self, request: MediaControlRequest) {
        match request {
            MediaControlRequest::Play => self.send_playback(Command::Resume),
            MediaControlRequest::Pause => self.send_playback(Command::Pause),
            MediaControlRequest::Toggle => self.toggle_playback(),
            MediaControlRequest::Stop => self.send_playback(Command::Stop),
            MediaControlRequest::Next => self.send_playback(Command::Next),
            MediaControlRequest::Previous => self.send_playback(Command::Previous),
            MediaControlRequest::SeekTo(position) => {
                let target = self
                    .player()
                    .and_then(Player::duration)
                    .map_or(position, |duration| position.min(duration));
                self.seek_from_system(target);
            }
            MediaControlRequest::SeekBy(offset) => {
                let Some(player) = self.player() else {
                    return;
                };
                let target = offset.apply(player.position, player.duration());
                self.seek_from_system(target);
            }
            MediaControlRequest::SetVolume(volume) => self.set_playback_volume(volume),
        }
    }

    pub(in crate::shell) fn media_changed(&mut self) {
        let update = self.player().and_then(Player::media_update);
        let background = self.background.clone();
        if let Some(media) = self.media.as_mut() {
            media.show(update, &background);
        }
    }

    fn seek_from_system(&mut self, target: Duration) {
        {
            let Some(player) = self.player_mut() else {
                return;
            };
            if player.current().is_none_or(Track::is_live) {
                return;
            }
            player.send(Command::Seek(target));
            player.show_position(target);
        }
        self.media_changed();
    }
}
