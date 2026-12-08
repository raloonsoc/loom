use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{App, AppContext, Context, Task, Window};
use loom_audio::Command;
use loom_domain::{PlaybackQueue, PlaybackState, SavedQueue};

use super::PlayerBar;

pub(in crate::app_shell) const QUEUE_SAVE_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum QueueSync {
    #[default]
    Saved,
    Changed,
    Saving,
    SavingWithChanges,
}

impl PlayerBar {
    pub(super) fn restore_queue(window: &Window, cx: &Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |bar, cx| {
            let Ok(library) = bar.read_with(cx, |bar, _| Arc::clone(&bar.library)) else {
                return;
            };
            let saved = cx
                .background_spawn(async move { library.play_queue() })
                .await;
            let saved = match saved {
                Ok(Some(saved)) => saved,
                Ok(None) => return,
                Err(error) => {
                    tracing::warn!(%error, "could not load the saved play queue");
                    return;
                }
            };
            if bar.update(cx, |bar, _| bar.cue(saved)).is_err() {
                tracing::debug!("the player closed before the saved queue arrived");
            }
        })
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

    pub(super) fn save_queue_periodically(window: &Window, cx: &Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |bar, cx| {
            loop {
                cx.background_executor().timer(QUEUE_SAVE_INTERVAL).await;
                let saved = bar.update(cx, |bar, cx| {
                    if bar.state == PlaybackState::Playing {
                        bar.queue_changed();
                        bar.sync_queue(cx);
                    }
                });
                if saved.is_err() {
                    return;
                }
            }
        })
    }

    pub(super) fn queue_changed(&mut self) {
        self.queue_sync = match self.queue_sync {
            QueueSync::Saved | QueueSync::Changed => QueueSync::Changed,
            QueueSync::Saving | QueueSync::SavingWithChanges => QueueSync::SavingWithChanges,
        };
    }

    pub(super) fn sync_queue(&mut self, cx: &mut Context<Self>) {
        if self.queue_sync != QueueSync::Changed
            || !matches!(self.state, PlaybackState::Playing | PlaybackState::Paused)
        {
            return;
        }
        let Some(save) = self.save_queue(cx) else {
            self.queue_sync = QueueSync::Saved;
            return;
        };
        self.queue_sync = QueueSync::Saving;
        cx.spawn(async move |bar, cx| {
            save.await;
            let finished = bar.update(cx, |bar, cx| {
                let changed = bar.queue_sync == QueueSync::SavingWithChanges;
                bar.queue_sync = if changed {
                    QueueSync::Changed
                } else {
                    QueueSync::Saved
                };
                bar.sync_queue(cx);
            });
            if finished.is_err() {
                tracing::debug!("the player closed while the queue was being saved");
            }
        })
        .detach();
    }

    pub(in crate::app_shell) fn save_queue(&self, cx: &App) -> Option<Task<()>> {
        let snapshot = self.queue_snapshot()?;
        let library = Arc::clone(&self.library);
        Some(cx.background_spawn(async move {
            if let Err(error) = library.save_play_queue(&snapshot) {
                tracing::warn!(%error, "the server did not save the play queue");
            }
        }))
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use gpui_kit as gpui;
    use gpui_kit::TestAppContext;
    use loom_audio::Command;
    use loom_domain::{
        AlbumId, PlaybackEvent, PlaybackQueue, PlaybackState, SavedQueue, Submission, TrackId,
    };

    use super::QUEUE_SAVE_INTERVAL;
    use crate::app_shell::player_bar::TOGGLE_ID;
    use crate::app_shell::player_bar::tests::{
        deliver, last_command, player_bar, start_first_track,
    };
    use crate::app_shell::test_support::{
        FakeConnector, FakeLibrary, click, open_first_album_from,
    };

    const ALBUM: &str = "album-0";
    const FOURTH_TRACK: usize = 3;
    const SAVED_AT: Duration = Duration::from_secs(135);
    const LISTENED: Duration = Duration::from_secs(50);

    fn saved_album() -> Option<SavedQueue> {
        let album = AlbumId::try_from(ALBUM).ok()?;
        let tracks = FakeLibrary::tracks(&album).ok()?;
        SavedQueue::new(tracks, FOURTH_TRACK, SAVED_AT).ok()
    }

    fn track(number: usize) -> Option<TrackId> {
        TrackId::try_from(format!("{ALBUM}-track-{number}")).ok()
    }

    #[gpui::test]
    fn a_saved_queue_is_restored_paused_at_its_track_and_position(cx: &mut TestAppContext) {
        let saved = saved_album();
        assert!(saved.is_some());
        let Some(saved) = saved else { return };
        let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_server_queue(
            saved.clone(),
        )));

        let opened = open_first_album_from(cx, Arc::clone(&connector));
        assert!(opened.is_some());
        let Some(opened) = opened else { return };

        assert_eq!(
            connector.player.commands().first(),
            Some(&Command::Cue {
                queue: PlaybackQueue::from(saved),
                position: SAVED_AT,
            })
        );
        let (Some(fourth), Some(first), Some(second), Some(third), Some(fifth)) =
            (track(FOURTH_TRACK), track(0), track(1), track(2), track(4))
        else {
            return;
        };
        deliver(
            &opened,
            cx,
            vec![
                PlaybackEvent::QueueChanged {
                    played: vec![first, second, third],
                    upcoming: vec![fifth],
                },
                PlaybackEvent::StateChanged(PlaybackState::Loading),
                PlaybackEvent::TrackStarted(fourth.clone()),
                PlaybackEvent::Progress { position: SAVED_AT },
                PlaybackEvent::StateChanged(PlaybackState::Paused),
            ],
        );
        let bar = player_bar(&opened, cx);
        assert!(bar.is_some());
        let Some(bar) = bar else { return };
        let shown = cx.read(|cx| {
            let bar = bar.read(cx);
            (bar.now.clone(), bar.position, bar.state)
        });
        assert_eq!(shown, (Some(fourth), SAVED_AT, PlaybackState::Paused));
        assert!(
            !connector
                .library
                .scrobbles()
                .iter()
                .any(|(_, submission)| *submission == Submission::NowPlaying),
            "a restored track is not announced before it plays"
        );

        assert!(click(cx, opened.window, TOGGLE_ID).is_some());
        assert_eq!(last_command(&opened), Some(Command::Resume));
    }

    #[gpui::test]
    fn nothing_is_cued_when_the_server_has_no_queue(cx: &mut TestAppContext) {
        let connector = Arc::new(FakeConnector::default());

        let opened = open_first_album_from(cx, Arc::clone(&connector));

        assert!(opened.is_some());
        assert!(
            !connector
                .player
                .commands()
                .iter()
                .any(|command| matches!(command, Command::Cue { .. }))
        );
    }

    #[gpui::test]
    fn queue_changes_save_the_whole_queue_with_the_current_track(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some());
        let Some((opened, _bar)) = started else {
            return;
        };
        let (Some(first), Some(second), Some(third), Some(fourth), Some(fifth)) =
            (track(0), track(1), track(2), track(3), track(4))
        else {
            return;
        };

        deliver(
            &opened,
            cx,
            vec![
                PlaybackEvent::QueueChanged {
                    played: vec![first],
                    upcoming: vec![third, fourth, fifth],
                },
                PlaybackEvent::StateChanged(PlaybackState::Loading),
                PlaybackEvent::TrackStarted(second.clone()),
                PlaybackEvent::Progress {
                    position: Duration::ZERO,
                },
                PlaybackEvent::StateChanged(PlaybackState::Playing),
            ],
        );

        let last = opened.connector.library.queue_saves().pop();
        assert!(last.is_some(), "the queue was saved");
        let Some(last) = last else { return };
        assert_eq!(last.tracks().len(), 5);
        assert_eq!(last.current(), 1);
        assert_eq!(
            last.tracks().get(last.current()).map(|track| &track.id),
            Some(&second)
        );
    }

    #[gpui::test]
    fn playing_saves_the_position_periodically(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let started = start_first_track(cx);
        assert!(started.is_some());
        let Some((opened, _bar)) = started else {
            return;
        };
        deliver(
            &opened,
            cx,
            vec![PlaybackEvent::Progress { position: LISTENED }],
        );

        cx.executor().advance_clock(QUEUE_SAVE_INTERVAL);
        cx.run_until_parked();

        assert_eq!(
            opened
                .connector
                .library
                .queue_saves()
                .last()
                .map(|saved| saved.position),
            Some(LISTENED)
        );
    }
}
