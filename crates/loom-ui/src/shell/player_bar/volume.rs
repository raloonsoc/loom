use std::time::Duration;

use loom_audio::Command;
use loom_domain::Volume;
use rune::Tx;

use super::{Player, Shell};
use crate::{Change, LineSliderEvent, Task};

pub(super) const VOLUME_SAVE_DELAY: Duration = Duration::from_millis(500);
const VOLUME_SAVE_TASK: &str = "loom-playback-volume";
pub(super) const MAX_VOLUME_PERCENT: u8 = 100;

pub(super) struct PendingVolume {
    volume: Volume,
    _save: Task,
}

impl Player {
    fn apply_volume(&mut self, volume: Volume) {
        let percent = f32::from(volume.percent());
        self.volume = volume;
        self.volume_level.set(percent);
        self.volume_fraction
            .set(percent / f32::from(MAX_VOLUME_PERCENT));
        self.send(Command::SetVolume(volume));
    }
}

pub(in crate::shell) fn volume_at(value: f32) -> Option<Volume> {
    (0..=MAX_VOLUME_PERCENT)
        .find(|percent| f32::from(*percent) >= value.round())
        .and_then(|percent| Volume::try_from(percent).ok())
}

impl Shell {
    pub(in crate::shell) fn set_volume_from_settings(&mut self, volume: Volume) {
        if let Some(player) = self.player_mut() {
            player.pending_volume = None;
            player.apply_volume(volume);
        }
    }

    pub(super) fn set_playback_volume(&mut self, volume: Volume) {
        let Some(browser) = self.browser_mut() else {
            return;
        };
        let Some(player) = browser.player.as_mut() else {
            return;
        };
        let owner = browser.id;
        player.apply_volume(volume);
        let save = self
            .background
            .after(VOLUME_SAVE_TASK, VOLUME_SAVE_DELAY, move |shell, _| {
                if shell.browser_owned(owner).is_some() {
                    shell.flush_playback_volume();
                }
                Change::Silent
            });
        match save {
            Ok(task) => {
                if let Some(player) = self.player_mut() {
                    player.pending_volume = Some(PendingVolume {
                        volume,
                        _save: task,
                    });
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not delay saving playback volume");
                self.save_playback_volume(volume);
            }
        }
    }

    pub(in crate::shell) fn flush_playback_volume(&mut self) {
        if let Some(pending) = self
            .player_mut()
            .and_then(|player| player.pending_volume.take())
        {
            self.save_playback_volume(pending.volume);
        }
    }

    fn save_playback_volume(&mut self, volume: Volume) {
        if self.settings.volume != volume {
            self.change_settings(|settings| settings.volume = volume);
        }
    }

    pub(super) fn toggle_playback_mute(&mut self) {
        if let Some(player) = self.player_mut() {
            let volume = if player.volume == Volume::MUTED {
                player.muted_from.take().unwrap_or_default()
            } else {
                player.muted_from = Some(player.volume);
                Volume::MUTED
            };
            player.apply_volume(volume);
        }
    }

    pub(super) fn on_volume_slider(&mut self, event: LineSliderEvent, tx: &mut Tx) {
        tx.live_only();
        let (LineSliderEvent::Change(value) | LineSliderEvent::Release(value)) = event;
        let volume = volume_at(value);
        let Some(volume) = volume else {
            return;
        };
        let Some(player) = self.player_mut() else {
            return;
        };
        player.apply_volume(volume);
        if matches!(event, LineSliderEvent::Release(_)) {
            player.pending_volume = None;
            self.save_playback_volume(volume);
        }
    }
}
