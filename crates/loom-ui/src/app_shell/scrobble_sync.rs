use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{AppContext, Context, Task};
use loom_domain::{Submission, TrackId};
use loom_subsonic::SubsonicError;

use crate::music_library::MusicLibrary;
use crate::scrobble_backlog::ScrobbleBacklog;

pub(super) const SCROBBLE_RETRY_INTERVAL: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flush {
    Idle,
    Running,
    RunningWithMore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Delivery {
    Confirmed,
    Rejected,
    Unreachable,
}

pub(super) struct ScrobbleSync {
    library: Arc<dyn MusicLibrary>,
    backlog: Arc<dyn ScrobbleBacklog>,
    flush: Flush,
    _retry: Task<()>,
}

impl ScrobbleSync {
    pub(super) fn new(
        library: Arc<dyn MusicLibrary>,
        backlog: Arc<dyn ScrobbleBacklog>,
        cx: &mut Context<Self>,
    ) -> Self {
        let retry = cx.spawn(async move |sync, cx| {
            loop {
                if sync.update(cx, ScrobbleSync::flush).is_err() {
                    return;
                }
                cx.background_executor()
                    .timer(SCROBBLE_RETRY_INTERVAL)
                    .await;
            }
        });
        Self {
            library,
            backlog,
            flush: Flush::Idle,
            _retry: retry,
        }
    }

    pub(super) fn report(&self, track: TrackId, submission: Submission, cx: &mut Context<Self>) {
        match submission {
            Submission::NowPlaying => self.announce(track, cx),
            Submission::Played { started_at } => {
                let backlog = Arc::clone(&self.backlog);
                let library = Arc::clone(&self.library);
                cx.spawn(async move |sync, cx| {
                    let kept = cx
                        .background_spawn(async move {
                            let kept = backlog.keep(&track, started_at);
                            if let Err(error) = &kept {
                                tracing::warn!(%error, "could not keep the play for retrying");
                                if let Err(error) = library.scrobble(&track, &submission) {
                                    tracing::warn!(%error, %track, "the server did not record the play");
                                }
                            }
                            kept
                        })
                        .await;
                    if kept.is_ok() && sync.update(cx, ScrobbleSync::flush).is_err() {
                        tracing::debug!("the library closed before the play was sent");
                    }
                })
                .detach();
            }
        }
    }

    fn announce(&self, track: TrackId, cx: &Context<Self>) {
        let library = Arc::clone(&self.library);
        cx.background_spawn(async move {
            if let Err(error) = library.scrobble(&track, &Submission::NowPlaying) {
                tracing::warn!(%error, %track, "the server did not show the track as now playing");
            }
        })
        .detach();
    }

    fn flush(&mut self, cx: &mut Context<Self>) {
        if self.flush != Flush::Idle {
            self.flush = Flush::RunningWithMore;
            return;
        }
        self.flush = Flush::Running;
        let library = Arc::clone(&self.library);
        let backlog = Arc::clone(&self.backlog);
        cx.spawn(async move |sync, cx| {
            cx.background_spawn(async move { send_pending(library.as_ref(), backlog.as_ref()) })
                .await;
            let finished = sync.update(cx, |sync, cx| {
                let more = sync.flush == Flush::RunningWithMore;
                sync.flush = Flush::Idle;
                if more {
                    sync.flush(cx);
                }
            });
            if finished.is_err() {
                tracing::debug!("the library closed while plays were being sent");
            }
        })
        .detach();
    }
}

fn send_pending(library: &dyn MusicLibrary, backlog: &dyn ScrobbleBacklog) {
    let pending = match backlog.pending() {
        Ok(pending) => pending,
        Err(error) => {
            tracing::warn!(%error, "could not read the plays waiting to be sent");
            return;
        }
    };
    for play in pending {
        let submission = Submission::Played {
            started_at: play.started_at,
        };
        match deliver(library.scrobble(&play.track, &submission)) {
            Delivery::Unreachable => return,
            Delivery::Rejected => {
                tracing::warn!(track = %play.track, "the server refused a play, dropping it");
            }
            Delivery::Confirmed => {}
        }
        if let Err(error) = backlog.remove(play.id) {
            tracing::warn!(%error, "could not forget a play the server answered");
            return;
        }
    }
}

fn deliver(result: Result<(), SubsonicError>) -> Delivery {
    match result {
        Ok(()) => Delivery::Confirmed,
        Err(SubsonicError::Server { .. }) => Delivery::Rejected,
        Err(error) => {
            tracing::debug!(%error, "the server is unreachable, keeping plays for later");
            Delivery::Unreachable
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use gpui_kit as gpui;
    use gpui_kit::TestAppContext;
    use loom_domain::{PlaybackEvent, PlaybackState, Submission, TrackId};

    use super::SCROBBLE_RETRY_INTERVAL;
    use crate::app_shell::player_bar::tests::{deliver, start_first_track_from};
    use crate::app_shell::test_support::{FakeConnector, OpenedAlbum, open_first_album_from};
    use crate::scrobble_backlog::ScrobbleBacklog;

    const TRACKS: [&str; 3] = ["album-0-track-0", "album-0-track-1", "album-0-track-2"];
    const STEP: Duration = Duration::from_secs(1);
    const PAST_THE_THRESHOLD: Duration = Duration::from_secs(100);

    fn listen_past_the_threshold(opened: &OpenedAlbum, cx: &mut TestAppContext) {
        let mut events = Vec::new();
        let mut position = Duration::ZERO;
        while position <= PAST_THE_THRESHOLD {
            events.push(PlaybackEvent::Progress { position });
            position += STEP;
        }
        deliver(opened, cx, events);
    }

    fn played(connector: &FakeConnector) -> Vec<(String, Submission)> {
        connector
            .library
            .scrobbles()
            .into_iter()
            .filter(|(_, submission)| matches!(submission, Submission::Played { .. }))
            .map(|(track, submission)| (track.to_string(), submission))
            .collect()
    }

    fn kept(connector: &FakeConnector) -> Vec<(String, Submission)> {
        connector
            .backlog
            .plays()
            .into_iter()
            .map(|play| {
                (
                    play.track.to_string(),
                    Submission::Played {
                        started_at: play.started_at,
                    },
                )
            })
            .collect()
    }

    #[gpui::test]
    fn plays_heard_offline_are_sent_in_order_once_the_server_is_back(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let connector = Arc::new(FakeConnector::default());
        connector.library.set_offline(true);
        let started = start_first_track_from(cx, Arc::clone(&connector));
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _bar)) = started else {
            return;
        };
        listen_past_the_threshold(&opened, cx);
        for track in &TRACKS[1..] {
            let Ok(track) = TrackId::try_from(*track) else {
                return;
            };
            deliver(
                &opened,
                cx,
                vec![
                    PlaybackEvent::StateChanged(PlaybackState::Loading),
                    PlaybackEvent::TrackStarted(track),
                    PlaybackEvent::StateChanged(PlaybackState::Playing),
                ],
            );
            listen_past_the_threshold(&opened, cx);
        }
        let waiting = kept(&connector);

        connector.library.set_offline(false);
        cx.executor().advance_clock(SCROBBLE_RETRY_INTERVAL);
        cx.run_until_parked();
        cx.executor().advance_clock(SCROBBLE_RETRY_INTERVAL);
        cx.run_until_parked();

        let order: Vec<&str> = waiting.iter().map(|(track, _)| track.as_str()).collect();
        assert_eq!(order, TRACKS);
        assert_eq!(played(&connector), waiting);
        assert_eq!(connector.backlog.plays(), Vec::new());
    }

    #[gpui::test]
    fn plays_kept_before_a_restart_are_sent_when_the_library_opens(cx: &mut TestAppContext) {
        let connector = Arc::new(FakeConnector::default());
        for track in TRACKS {
            let Ok(track) = TrackId::try_from(track) else {
                return;
            };
            let kept = connector
                .backlog
                .keep(&track, std::time::SystemTime::UNIX_EPOCH);
            assert!(kept.is_ok());
        }
        let waiting = kept(&connector);

        let opened = open_first_album_from(cx, Arc::clone(&connector));
        cx.run_until_parked();

        assert!(opened.is_some());
        assert_eq!(played(&connector), waiting);
        assert_eq!(connector.backlog.plays(), Vec::new());
    }

    #[gpui::test]
    fn plays_sent_online_leave_nothing_waiting(cx: &mut TestAppContext) {
        let connector = Arc::new(FakeConnector::default());
        let started = start_first_track_from(cx, Arc::clone(&connector));
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _bar)) = started else {
            return;
        };

        listen_past_the_threshold(&opened, cx);

        assert_eq!(played(&connector).len(), 1);
        assert_eq!(connector.backlog.plays(), Vec::new());
    }
}
