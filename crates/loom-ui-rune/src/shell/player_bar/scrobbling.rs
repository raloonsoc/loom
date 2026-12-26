use std::time::{Duration, SystemTime};

use loom_domain::{PlaybackState, Scrobble, ScrobbleTracker, Submission, Track, TrackId};

use super::Player;
use crate::shell::scrobble_sync::ScrobbleSync;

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

impl Player {
    pub(super) fn begin_listening(&mut self, track: &TrackId, scrobbles: &ScrobbleSync) {
        if self.tracks.get(track).is_some_and(Track::is_live) {
            self.listening = None;
            return;
        }
        let duration = self.tracks.get(track).and_then(|known| known.duration);
        self.listening = Some(Listening {
            track: track.clone(),
            tracker: ScrobbleTracker::new(duration),
            announcement: Announcement::Pending,
        });
        self.announce(scrobbles);
    }

    pub(super) fn announce(&mut self, scrobbles: &ScrobbleSync) {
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
        scrobbles.report(track, Submission::NowPlaying);
    }

    pub(super) fn count_listened(&mut self, position: Duration, scrobbles: &ScrobbleSync) {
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
        scrobbles.report(track, Submission::Played { started_at });
    }
}
