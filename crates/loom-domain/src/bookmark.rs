use std::time::Duration;

use crate::id::TrackId;
use crate::library::Track;

pub const BOOKMARK_MIN_LENGTH: Duration = Duration::from_mins(20);
const BOOKMARK_MIN_POSITION: Duration = Duration::from_secs(30);
const FINISHED_MARGIN: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bookmark {
    pub track: TrackId,
    pub position: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookmarkChange {
    Save(Bookmark),
    Delete(TrackId),
}

impl Track {
    #[must_use]
    pub fn is_bookmarkable(&self) -> bool {
        !self.is_live()
            && self
                .duration
                .is_some_and(|duration| duration >= BOOKMARK_MIN_LENGTH)
    }

    #[must_use]
    pub fn resumes_at(&self, position: Duration) -> bool {
        self.is_bookmarkable() && position >= BOOKMARK_MIN_POSITION && !self.finished_at(position)
    }

    fn finished_at(&self, position: Duration) -> bool {
        self.duration
            .is_some_and(|duration| position.saturating_add(FINISHED_MARGIN) >= duration)
    }
}

impl BookmarkChange {
    #[must_use]
    pub fn leaving(track: &Track, position: Duration) -> Option<Self> {
        if !track.is_bookmarkable() {
            return None;
        }
        if track.finished_at(position) {
            return Some(Self::Delete(track.id.clone()));
        }
        (position >= BOOKMARK_MIN_POSITION).then(|| {
            Self::Save(Bookmark {
                track: track.id.clone(),
                position,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Bookmark, BookmarkChange};
    use crate::Track;

    const MIX: &str = "mix";
    const TWO_HOURS: Duration = Duration::from_hours(2);
    const SONG_LENGTH: Duration = Duration::from_mins(4);
    const STOPPED_AT: Duration = Duration::from_secs(47 * 60 + 10);
    const BARELY_STARTED: Duration = Duration::from_secs(5);
    const NEAR_THE_END: Duration = Duration::from_secs(2 * 60 * 60 - 10);

    fn track(duration: Duration) -> Option<Track> {
        let mut track = crate::queue::tests::track(MIX).ok()?;
        track.duration = Some(duration);
        Some(track)
    }

    #[test]
    fn leaving_a_long_mix_midway_saves_the_position() {
        let mix = track(TWO_HOURS);

        let change = mix
            .as_ref()
            .and_then(|mix| BookmarkChange::leaving(mix, STOPPED_AT));

        assert_eq!(
            change,
            mix.map(|mix| BookmarkChange::Save(Bookmark {
                track: mix.id,
                position: STOPPED_AT,
            }))
        );
    }

    #[test]
    fn finishing_a_long_mix_deletes_its_bookmark() {
        let mix = track(TWO_HOURS);

        let change = mix
            .as_ref()
            .and_then(|mix| BookmarkChange::leaving(mix, NEAR_THE_END));

        assert_eq!(change, mix.map(|mix| BookmarkChange::Delete(mix.id)));
    }

    #[test]
    fn short_tracks_and_barely_started_mixes_leave_no_bookmark() {
        let song = track(SONG_LENGTH);
        let mix = track(TWO_HOURS);

        assert_eq!(
            song.and_then(|song| BookmarkChange::leaving(&song, Duration::from_mins(2))),
            None
        );
        assert_eq!(
            mix.and_then(|mix| BookmarkChange::leaving(&mix, BARELY_STARTED)),
            None
        );
    }

    #[test]
    fn a_mix_offers_to_resume_only_between_the_start_and_the_end() {
        let mix = track(TWO_HOURS);

        let offers = [BARELY_STARTED, STOPPED_AT, NEAR_THE_END]
            .map(|position| mix.as_ref().is_some_and(|mix| mix.resumes_at(position)));

        assert_eq!(offers, [false, true, false]);
    }
}
