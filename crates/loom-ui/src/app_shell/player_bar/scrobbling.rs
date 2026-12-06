use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gpui_kit::{AppContext, Context};
use loom_domain::{PlaybackState, Scrobble, ScrobbleTracker, Submission, TrackId};

use super::PlayerBar;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Announcement {
    Pending,
    Announced { started_at: SystemTime },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Listening {
    track: TrackId,
    tracker: ScrobbleTracker,
    announcement: Announcement,
}

impl PlayerBar {
    pub(super) fn begin_listening(&mut self, track: &TrackId, cx: &mut Context<Self>) {
        let duration = self.tracks.get(track).and_then(|known| known.duration);
        self.listening = Some(Listening {
            track: track.clone(),
            tracker: ScrobbleTracker::new(duration),
            announcement: Announcement::Pending,
        });
        self.announce(cx);
    }

    pub(super) fn announce(&mut self, cx: &mut Context<Self>) {
        if self.state != PlaybackState::Playing {
            return;
        }
        let Some(listening) = self
            .listening
            .as_mut()
            .filter(|listening| listening.announcement == Announcement::Pending)
        else {
            return;
        };
        listening.announcement = Announcement::Announced {
            started_at: SystemTime::now(),
        };
        let track = listening.track.clone();
        self.report(track, Submission::NowPlaying, cx);
    }

    pub(super) fn count_listened(&mut self, position: Duration, cx: &mut Context<Self>) {
        let Some(listening) = self.listening.as_mut() else {
            return;
        };
        if listening.tracker.observe(position) == Scrobble::NotDue {
            return;
        }
        let Announcement::Announced { started_at } = listening.announcement else {
            return;
        };
        let track = listening.track.clone();
        self.report(track, Submission::Played { started_at }, cx);
    }

    fn report(&self, track: TrackId, submission: Submission, cx: &Context<Self>) {
        let library = Arc::clone(&self.library);
        cx.background_spawn(async move {
            if let Err(error) = library.scrobble(&track, &submission) {
                tracing::warn!(%error, %track, "the server did not record the playback report");
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui_kit as gpui;
    use gpui_kit::TestAppContext;
    use loom_domain::{PlaybackEvent, PlaybackState, Submission, TrackId};

    use crate::app_shell::player_bar::tests::{deliver, start_first_track};
    use crate::app_shell::test_support::OpenedAlbum;

    const FIRST_TRACK: &str = "album-0-track-0";
    const SECOND_TRACK: &str = "album-0-track-1";
    const STEP: Duration = Duration::from_secs(1);
    const PAST_THE_THRESHOLD: Duration = Duration::from_secs(100);
    const SKIPPED_AT: Duration = Duration::from_secs(20);
    const SEEK_TARGET: Duration = Duration::from_secs(150);

    fn progress(from: Duration, to: Duration) -> Vec<PlaybackEvent> {
        let mut events = Vec::new();
        let mut position = from;
        while position <= to {
            events.push(PlaybackEvent::Progress { position });
            position += STEP;
        }
        events
    }

    fn kinds(opened: &OpenedAlbum) -> Vec<(String, &'static str)> {
        opened
            .connector
            .library
            .scrobbles()
            .into_iter()
            .map(|(track, submission)| {
                let kind = match submission {
                    Submission::NowPlaying => "now playing",
                    Submission::Played { .. } => "played",
                };
                (track.to_string(), kind)
            })
            .collect()
    }

    fn id(track: &str) -> Option<TrackId> {
        TrackId::try_from(track).ok()
    }

    #[gpui::test]
    fn listening_past_the_threshold_reports_now_playing_then_one_play(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _bar)) = started else {
            return;
        };

        deliver(&opened, cx, progress(Duration::ZERO, PAST_THE_THRESHOLD));

        assert_eq!(
            kinds(&opened),
            vec![
                (FIRST_TRACK.to_owned(), "now playing"),
                (FIRST_TRACK.to_owned(), "played"),
            ]
        );
    }

    #[gpui::test]
    fn skipping_early_records_no_play(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _bar)) = started else {
            return;
        };
        let Some(second) = id(SECOND_TRACK) else {
            return;
        };

        deliver(&opened, cx, progress(Duration::ZERO, SKIPPED_AT));
        deliver(
            &opened,
            cx,
            vec![
                PlaybackEvent::StateChanged(PlaybackState::Loading),
                PlaybackEvent::TrackStarted(second),
                PlaybackEvent::StateChanged(PlaybackState::Playing),
            ],
        );

        assert_eq!(
            kinds(&opened),
            vec![
                (FIRST_TRACK.to_owned(), "now playing"),
                (SECOND_TRACK.to_owned(), "now playing"),
            ]
        );
    }

    #[gpui::test]
    fn seeking_past_the_middle_records_no_play(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _bar)) = started else {
            return;
        };

        deliver(&opened, cx, progress(Duration::ZERO, SKIPPED_AT));
        deliver(&opened, cx, progress(SEEK_TARGET, SEEK_TARGET + SKIPPED_AT));

        assert_eq!(
            kinds(&opened),
            vec![(FIRST_TRACK.to_owned(), "now playing")]
        );
    }

    #[gpui::test]
    fn a_track_loaded_paused_is_not_announced_until_it_plays(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _bar)) = started else {
            return;
        };
        let Some(second) = id(SECOND_TRACK) else {
            return;
        };

        deliver(
            &opened,
            cx,
            vec![
                PlaybackEvent::StateChanged(PlaybackState::Paused),
                PlaybackEvent::TrackStarted(second),
            ],
        );
        let before_playing = kinds(&opened).len();
        deliver(
            &opened,
            cx,
            vec![PlaybackEvent::StateChanged(PlaybackState::Playing)],
        );

        assert_eq!(before_playing, 1);
        assert_eq!(
            kinds(&opened).last(),
            Some(&(SECOND_TRACK.to_owned(), "now playing"))
        );
    }
}
