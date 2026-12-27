use std::time::Duration;

use loom_audio::Command;
use loom_domain::{
    PlaybackState, RepeatMode, SeekDirection, SeekOffset, ShuffleMode, Track, Volume,
};
use rune::{El, Tx};

use super::{Sheet, Shell, random_seed};
use crate::keymap::{
    CloseNowPlaying, CycleRepeat, NextTrack, PreviousTrack, SeekBackward, SeekForward, ToggleMute,
    TogglePlayback, ToggleShuffle, VolumeDown, VolumeUp,
};

const SEEK_STEP: Duration = Duration::from_secs(5);
const VOLUME_STEP: u8 = 5;

pub(in crate::shell) fn on_playback_keys(element: El) -> El {
    element
        .on_action::<Shell, TogglePlayback>(|shell, tx| {
            if !shell.toggle_playback() {
                tx.live_only();
            }
            true
        })
        .on_action::<Shell, NextTrack>(|shell, tx| {
            if !shell.send_playback(Command::Next) {
                tx.live_only();
            }
            true
        })
        .on_action::<Shell, PreviousTrack>(|shell, tx| {
            if !shell.send_playback(Command::Previous) {
                tx.live_only();
            }
            true
        })
        .on_action::<Shell, SeekForward>(|shell, tx| {
            let moved_line = shell.seek_relative(SeekDirection::Forward);
            if !moved_line {
                tx.live_only();
            }
            true
        })
        .on_action::<Shell, SeekBackward>(|shell, tx| {
            let moved_line = shell.seek_relative(SeekDirection::Backward);
            if !moved_line {
                tx.live_only();
            }
            true
        })
        .on_action::<Shell, VolumeUp>(|shell, tx| {
            shell.step_volume(true);
            tx.live_only();
            true
        })
        .on_action::<Shell, VolumeDown>(|shell, tx| {
            shell.step_volume(false);
            tx.live_only();
            true
        })
        .on_action::<Shell, ToggleMute>(|shell, tx| {
            shell.toggle_playback_mute();
            tx.live_only();
            true
        })
        .on_action::<Shell, ToggleShuffle>(|shell, _| {
            shell.toggle_shuffle();
            true
        })
        .on_action::<Shell, CycleRepeat>(|shell, _| {
            shell.cycle_repeat();
            true
        })
        .on_action::<Shell, CloseNowPlaying>(Shell::dismiss_now_playing_layer)
}

impl Shell {
    pub(super) fn send_playback(&mut self, command: Command) -> bool {
        let mut cleared = false;
        if let Some(player) = self.player_mut() {
            if matches!(command, Command::Previous) && player.is_waiting_for_requested() {
                player.requested_position = Duration::ZERO;
                player.sync_display();
            }
            if matches!(
                command,
                Command::Next | Command::Previous | Command::JumpTo(_) | Command::Stop
            ) {
                cleared = player.stream_status.health.is_disrupted();
                player.clear_stream_status();
            }
            player.send(command);
        }
        cleared
    }

    pub(in crate::shell) fn toggle_playback(&self) -> bool {
        if let Some(player) = self.player() {
            if player.stream_status.health.is_interrupted() {
                player.send(Command::Retry);
                return true;
            }
            player.send(match player.state {
                PlaybackState::Playing | PlaybackState::Loading => Command::Pause,
                PlaybackState::Paused | PlaybackState::Stopped => Command::Resume,
            });
        }
        false
    }

    fn dismiss_now_playing_layer(&mut self, tx: &mut Tx) -> bool {
        if self.output_picker_is_open() {
            self.close_output_picker();
            return true;
        }
        if self
            .player()
            .is_none_or(|player| player.sheet != Sheet::Open)
        {
            return false;
        }
        self.collapse_now_playing(tx);
        true
    }

    fn seek_relative(&mut self, direction: SeekDirection) -> bool {
        let moved_line = {
            let Some(player) = self.player_mut() else {
                return false;
            };
            if player.state == PlaybackState::Stopped || player.current().is_none_or(Track::is_live)
            {
                return false;
            }
            let offset = SeekOffset {
                direction,
                amount: SEEK_STEP,
            };
            let target = offset.apply(player.seek_position(), player.duration());
            player.send(Command::Seek(target));
            player.show_seek_position(target)
        };
        self.media_changed();
        moved_line
    }

    fn step_volume(&mut self, louder: bool) {
        let Some(player) = self.player() else { return };
        let percent = player.volume.percent();
        let volume = if louder {
            Volume::try_from(percent.saturating_add(VOLUME_STEP)).unwrap_or(Volume::FULL)
        } else {
            Volume::try_from(percent.saturating_sub(VOLUME_STEP)).unwrap_or(Volume::MUTED)
        };
        self.set_playback_volume(volume);
    }

    pub(super) fn toggle_shuffle(&mut self) {
        if let Some(player) = self.player_mut() {
            let (mode, command) = match player.shuffle {
                ShuffleMode::Off => (ShuffleMode::On, Command::EnableShuffle(random_seed())),
                ShuffleMode::On => (ShuffleMode::Off, Command::DisableShuffle),
            };
            player.shuffle = mode;
            player.send(command);
            self.save_playback_modes();
        }
    }

    pub(super) fn cycle_repeat(&mut self) {
        if let Some(player) = self.player_mut() {
            player.repeat = match player.repeat {
                RepeatMode::Off => RepeatMode::All,
                RepeatMode::All => RepeatMode::One,
                RepeatMode::One => RepeatMode::Off,
            };
            player.send(Command::SetRepeat(player.repeat));
            self.save_playback_modes();
        }
    }
}
