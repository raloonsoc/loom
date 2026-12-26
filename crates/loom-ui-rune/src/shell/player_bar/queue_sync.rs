use std::ops::ControlFlow;
use std::sync::Arc;
use std::time::Duration;

use loom_audio::Command;
use loom_domain::{PlaybackQueue, PlaybackState, SavedQueue};
use loom_subsonic::SubsonicError;

use super::super::library::PageId;
use super::{Player, Shell};
use crate::background::Change;

pub(in crate::shell) const QUEUE_SAVE_INTERVAL: Duration = Duration::from_secs(30);
pub(in crate::shell) const RESTORE_QUEUE_TASK: &str = "loom-load-play-queue";
pub(in crate::shell) const SAVE_QUEUE_TASK: &str = "loom-save-play-queue";
pub(in crate::shell) const PERIODIC_QUEUE_TASK: &str = "loom-save-play-queue-periodic";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum QueueSync {
    #[default]
    Saved,
    Changed,
    Saving,
    SavingWithChanges,
}

impl Player {
    pub(in crate::shell) fn start_queue_sync(&mut self) {
        self.restore_queue();
        self.save_queue_periodically();
    }

    fn restore_queue(&mut self) {
        let library = Arc::clone(&self.library);
        let owner = self.owner;
        let scheduled = self.background.run(
            RESTORE_QUEUE_TASK,
            move || library.play_queue(),
            move |shell, result, _| shell.finish_restore_queue(owner, result),
        );
        match scheduled {
            Ok(task) => self.restore_task = Some(task),
            Err(error) => tracing::warn!(%error, "could not restore the saved play queue"),
        }
    }

    fn cue(&mut self, saved: SavedQueue) {
        if self.now.is_some() || self.state != PlaybackState::Stopped {
            return;
        }
        self.tracks = saved
            .tracks()
            .iter()
            .map(|track| (track.id.clone(), track.clone()))
            .collect();
        let position = saved.position;
        let mut queue = PlaybackQueue::from(saved);
        queue.set_repeat(self.repeat);
        self.send(Command::Cue { queue, position });
    }

    fn save_queue_periodically(&mut self) {
        let owner = self.owner;
        let scheduled =
            self.background
                .every(PERIODIC_QUEUE_TASK, QUEUE_SAVE_INTERVAL, move |shell, _| {
                    let Some(player) = shell
                        .browser_owned_mut(owner)
                        .and_then(|browser| browser.player.as_mut())
                    else {
                        return ControlFlow::Break(Change::Silent);
                    };
                    if player.state == PlaybackState::Playing {
                        player.queue_changed();
                        player.sync_queue();
                    }
                    ControlFlow::Continue(Change::Silent)
                });
        match scheduled {
            Ok(task) => self.periodic_queue_task = Some(task),
            Err(error) => tracing::warn!(%error, "could not schedule saving the play queue"),
        }
    }

    pub(super) fn queue_changed(&mut self) {
        self.queue_sync = match self.queue_sync {
            QueueSync::Saved | QueueSync::Changed => QueueSync::Changed,
            QueueSync::Saving | QueueSync::SavingWithChanges => QueueSync::SavingWithChanges,
        };
    }

    pub(super) fn sync_queue(&mut self) {
        if self.queue_sync != QueueSync::Changed
            || !matches!(self.state, PlaybackState::Playing | PlaybackState::Paused)
        {
            return;
        }
        let Some(snapshot) = self.queue_snapshot() else {
            self.queue_sync = QueueSync::Saved;
            return;
        };
        self.queue_sync = QueueSync::Saving;
        let library = Arc::clone(&self.library);
        let owner = self.owner;
        let scheduled = self.background.run(
            SAVE_QUEUE_TASK,
            move || {
                if let Err(error) = library.save_play_queue(&snapshot) {
                    tracing::warn!(%error, "the server did not save the play queue");
                }
            },
            move |shell, (), _| {
                let Some(player) = shell
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.player.as_mut())
                else {
                    return Change::Silent;
                };
                let changed = player.queue_sync == QueueSync::SavingWithChanges;
                player.queue_sync = if changed {
                    QueueSync::Changed
                } else {
                    QueueSync::Saved
                };
                player.sync_queue();
                Change::Silent
            },
        );
        match scheduled {
            Ok(task) => task.detach(),
            Err(error) => {
                tracing::warn!(%error, "could not save the play queue");
                self.queue_sync = QueueSync::Saved;
            }
        }
    }

    fn queue_snapshot(&self) -> Option<SavedQueue> {
        let now = self.now.as_ref()?;
        let tracks = self
            .played
            .iter()
            .chain(std::iter::once(now))
            .chain(&self.upcoming)
            .map(|id| {
                self.tracks
                    .get(id)
                    .filter(|track| !track.is_live())
                    .cloned()
            })
            .collect::<Option<Vec<_>>>()?;
        SavedQueue::new(tracks, self.played.len(), self.position).ok()
    }
}

impl Shell {
    pub(super) fn finish_restore_queue(
        &mut self,
        owner: PageId,
        result: Result<Option<SavedQueue>, SubsonicError>,
    ) -> Change {
        match result {
            Ok(Some(saved)) => {
                if let Some(player) = self
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.player.as_mut())
                {
                    player.cue(saved);
                } else {
                    tracing::debug!("the player closed before the saved queue arrived");
                }
            }
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(%error, "could not load the saved play queue");
            }
        }
        Change::Silent
    }

    pub(in crate::shell) fn start_queue_sync(&mut self, owner: PageId) {
        let Some(player) = self
            .browser_owned_mut(owner)
            .and_then(|browser| browser.player.as_mut())
        else {
            return;
        };
        player.start_queue_sync();
    }

    pub(in crate::shell) fn save_queue_before_close(&mut self) {
        let Some((library, snapshot)) = self.browser().and_then(|browser| {
            let player = browser.player.as_ref()?;
            Some((Arc::clone(&browser.library), player.queue_snapshot()?))
        }) else {
            return;
        };
        self.saves.push(move || {
            if let Err(error) = library.save_play_queue(&snapshot) {
                tracing::warn!(%error, "the server did not save the play queue");
            }
        });
    }
}
