mod insert;
mod reorder;
mod saved;
mod shuffle;

use std::collections::HashSet;
use std::time::Duration;

use thiserror::Error;

use crate::id::TrackId;
use crate::library::Track;

pub use insert::QueuePlacement;
pub use reorder::QueueMove;
pub use saved::SavedQueue;
pub use shuffle::ShuffleSeed;

pub const PREVIOUS_RESTART_THRESHOLD: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ShuffleMode {
    #[default]
    Off,
    On,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Advance {
    EndOfTrack,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Previous {
    RestartCurrent,
    Moved,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum QueueError {
    #[error("start position {start} is outside a queue of {len} tracks")]
    StartOutOfRange { start: usize, len: usize },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaybackQueue {
    tracks: Vec<Track>,
    order: Vec<usize>,
    cursor: usize,
    manual: HashSet<usize>,
    repeat: RepeatMode,
    shuffle: ShuffleMode,
}

impl PlaybackQueue {
    /// # Errors
    ///
    /// Returns [`QueueError::StartOutOfRange`] when `start` does not index a track in `tracks`.
    pub fn new(tracks: Vec<Track>, start: usize) -> Result<Self, QueueError> {
        if start >= tracks.len() {
            return Err(QueueError::StartOutOfRange {
                start,
                len: tracks.len(),
            });
        }

        Ok(Self {
            order: (0..tracks.len()).collect(),
            tracks,
            cursor: start,
            manual: HashSet::new(),
            repeat: RepeatMode::default(),
            shuffle: ShuffleMode::default(),
        })
    }

    #[must_use]
    pub fn current(&self) -> Option<&Track> {
        self.order
            .get(self.cursor)
            .and_then(|&index| self.tracks.get(index))
    }

    pub fn upcoming(&self) -> impl Iterator<Item = &Track> {
        self.order
            .iter()
            .skip(self.cursor + 1)
            .filter_map(|&index| self.tracks.get(index))
    }

    pub fn played(&self) -> impl Iterator<Item = &Track> {
        self.order
            .iter()
            .take(self.cursor)
            .filter_map(|&index| self.tracks.get(index))
    }

    #[must_use]
    pub fn repeat_mode(&self) -> RepeatMode {
        self.repeat
    }

    #[must_use]
    pub fn shuffle_mode(&self) -> ShuffleMode {
        self.shuffle
    }

    pub fn set_repeat(&mut self, repeat: RepeatMode) {
        self.repeat = repeat;
    }

    pub fn advance(&mut self, advance: Advance) -> Option<&Track> {
        let next = self.next_cursor(advance)?;
        if next == 0 && !self.repeats_current(advance) {
            self.manual.clear();
        }
        self.cursor = next;
        self.current()
    }

    #[must_use]
    pub fn following(&self) -> Option<&Track> {
        self.order
            .get(self.next_cursor(Advance::EndOfTrack)?)
            .and_then(|&index| self.tracks.get(index))
    }

    fn next_cursor(&self, advance: Advance) -> Option<usize> {
        if self.order.is_empty() {
            return None;
        }
        if self.repeats_current(advance) {
            return Some(self.cursor);
        }
        let next = self.cursor + 1;
        if next < self.order.len() {
            return Some(next);
        }
        self.wraps().then_some(0)
    }

    fn repeats_current(&self, advance: Advance) -> bool {
        advance == Advance::EndOfTrack && self.repeat == RepeatMode::One
    }

    pub fn previous(&mut self, elapsed: Duration) -> Option<Previous> {
        if self.order.is_empty() {
            return None;
        }
        if elapsed >= PREVIOUS_RESTART_THRESHOLD {
            return Some(Previous::RestartCurrent);
        }

        if let Some(previous) = self.cursor.checked_sub(1) {
            self.move_back_to(previous);
        } else if self.wraps() {
            self.order.sort_by_key(|index| self.manual.contains(index));
            self.cursor = self.order.len().saturating_sub(self.manual.len() + 1);
        } else {
            return Some(Previous::RestartCurrent);
        }

        Some(Previous::Moved)
    }

    pub fn jump_to(&mut self, track: &TrackId) -> Option<&Track> {
        let matches = |&index: &usize| {
            self.tracks
                .get(index)
                .is_some_and(|queued| &queued.id == track)
        };
        let target = self
            .order
            .iter()
            .skip(self.cursor + 1)
            .position(matches)
            .map(|offset| self.cursor + 1 + offset)
            .or_else(|| self.order.iter().position(matches))?;
        if target < self.cursor {
            self.move_back_to(target);
        } else {
            self.cursor = target;
        }
        self.current()
    }

    pub fn enable_shuffle(&mut self, seed: ShuffleSeed) {
        if self.shuffle == ShuffleMode::On {
            return;
        }
        self.shuffle = ShuffleMode::On;
        let Some(&playing) = self.order.get(self.cursor) else {
            return;
        };
        let pending = self.pending_manual().to_vec();

        let mut remaining: Vec<usize> = (0..self.tracks.len())
            .filter(|index| *index != playing && !pending.contains(index))
            .collect();
        seed.shuffle(&mut remaining);

        self.manual
            .retain(|index| *index == playing || pending.contains(index));
        self.order = std::iter::once(playing)
            .chain(pending)
            .chain(remaining)
            .collect();
        self.cursor = 0;
    }

    pub fn disable_shuffle(&mut self) {
        if self.shuffle == ShuffleMode::Off {
            return;
        }
        self.shuffle = ShuffleMode::Off;
        let Some(&playing) = self.order.get(self.cursor) else {
            return;
        };
        let pending = self.pending_manual().to_vec();

        self.manual
            .retain(|index| *index == playing || pending.contains(index));
        let (before, after): (Vec<usize>, Vec<usize>) = (0..self.tracks.len())
            .filter(|index| *index != playing && !pending.contains(index))
            .partition(|&index| index < playing);
        self.cursor = before.len();
        self.order = before
            .into_iter()
            .chain(std::iter::once(playing))
            .chain(pending)
            .chain(after)
            .collect();
    }

    fn wraps(&self) -> bool {
        self.repeat != RepeatMode::Off
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::credits::ArtistCredits;
    use crate::id::IdError;
    use crate::library::{Favorite, TrackOrigin};
    use crate::rating::Rating;
    use crate::replay_gain::ReplayGain;
    use crate::track_format::TrackFormat;

    pub(crate) const SEED: ShuffleSeed = ShuffleSeed(42);
    const TRACK_COUNT: usize = 10;

    pub(crate) fn track(id: &str) -> Result<Track, IdError> {
        Ok(Track {
            id: TrackId::try_from(id)?,
            title: id.to_owned(),
            album: None,
            album_id: None,
            artists: ArtistCredits::default(),
            album_artists: ArtistCredits::default(),
            contributors: Vec::new(),
            track_number: None,
            disc_number: None,
            year: None,
            genre: None,
            duration: None,
            cover_art: None,
            rating: Rating::Unrated,
            favorite: Favorite::Unstarred,
            replay_gain: ReplayGain::default(),
            format: TrackFormat::default(),
            last_played: None,
            origin: TrackOrigin::Library,
        })
    }

    fn tracks(count: usize) -> Result<Vec<Track>, IdError> {
        (0..count).map(|n| track(&format!("track-{n}"))).collect()
    }

    pub(crate) fn queue(
        count: usize,
        start: usize,
    ) -> Result<PlaybackQueue, Box<dyn std::error::Error>> {
        Ok(PlaybackQueue::new(tracks(count)?, start)?)
    }

    pub(crate) fn current_title(queue: &PlaybackQueue) -> Option<&str> {
        queue.current().map(|track| track.title.as_str())
    }

    pub(crate) fn upcoming_titles(queue: &PlaybackQueue) -> Vec<&str> {
        queue.upcoming().map(|track| track.title.as_str()).collect()
    }

    #[test]
    fn enabling_shuffle_keeps_current_track_and_disabling_resumes_original_order_from_it()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut queue = queue(TRACK_COUNT, 3)?;
        let original_upcoming: Vec<String> = upcoming_titles(&queue)
            .into_iter()
            .map(str::to_owned)
            .collect();

        queue.enable_shuffle(SEED);

        assert_eq!(queue.shuffle_mode(), ShuffleMode::On);
        assert_eq!(current_title(&queue), Some("track-3"));
        assert_ne!(upcoming_titles(&queue), original_upcoming);

        let playing = queue
            .advance(Advance::Skip)
            .map(|track| track.title.clone())
            .ok_or("shuffled queue should have a next track")?;

        queue.disable_shuffle();

        assert_eq!(queue.shuffle_mode(), ShuffleMode::Off);
        assert_eq!(current_title(&queue), Some(playing.as_str()));
        let position: usize = playing.trim_start_matches("track-").parse()?;
        let expected: Vec<String> = (position + 1..TRACK_COUNT)
            .map(|n| format!("track-{n}"))
            .collect();
        assert_eq!(upcoming_titles(&queue), expected);

        Ok(())
    }

    #[test]
    fn shuffled_queue_plays_every_track_exactly_once() -> Result<(), Box<dyn std::error::Error>> {
        let mut queue = queue(TRACK_COUNT, 5)?;

        queue.enable_shuffle(SEED);

        let mut played: Vec<&str> = current_title(&queue).into_iter().collect();
        played.extend(upcoming_titles(&queue));
        played.sort_unstable();
        let mut expected = tracks(TRACK_COUNT)?;
        expected.sort_unstable_by(|left, right| left.title.cmp(&right.title));
        let expected: Vec<&str> = expected.iter().map(|track| track.title.as_str()).collect();
        assert_eq!(played, expected);

        Ok(())
    }

    #[test]
    fn same_seed_shuffles_the_queue_into_the_same_order() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut first = queue(TRACK_COUNT, 0)?;
        let mut second = queue(TRACK_COUNT, 0)?;

        first.enable_shuffle(SEED);
        second.enable_shuffle(SEED);

        assert_eq!(upcoming_titles(&first), upcoming_titles(&second));

        Ok(())
    }

    #[test]
    fn played_lists_the_tracks_before_the_current_one_in_play_order()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut queue = queue(4, 1)?;

        queue.advance(Advance::Skip);

        let played: Vec<&str> = queue.played().map(|track| track.title.as_str()).collect();
        assert_eq!(played, vec!["track-0", "track-1"]);
        Ok(())
    }

    #[test]
    fn rejects_a_start_position_outside_the_queue() -> Result<(), IdError> {
        assert_eq!(
            PlaybackQueue::new(tracks(2)?, 2),
            Err(QueueError::StartOutOfRange { start: 2, len: 2 })
        );
        assert_eq!(
            PlaybackQueue::new(Vec::new(), 0),
            Err(QueueError::StartOutOfRange { start: 0, len: 0 })
        );

        Ok(())
    }

    #[test]
    fn empty_queue_has_no_current_track_and_never_moves() {
        let mut queue = PlaybackQueue::default();

        queue.enable_shuffle(SEED);
        queue.set_repeat(RepeatMode::All);

        assert_eq!(queue.current(), None);
        assert_eq!(queue.advance(Advance::Skip), None);
        assert_eq!(queue.advance(Advance::EndOfTrack), None);
        assert_eq!(queue.previous(Duration::ZERO), None);
        assert_eq!(queue.upcoming().count(), 0);

        queue.disable_shuffle();

        assert_eq!(queue.current(), None);
    }

    #[test]
    fn advances_to_the_next_track_in_order() -> Result<(), Box<dyn std::error::Error>> {
        let mut queue = queue(3, 0)?;

        let next = queue
            .advance(Advance::EndOfTrack)
            .map(|track| track.title.clone());

        assert_eq!(next.as_deref(), Some("track-1"));
        assert_eq!(current_title(&queue), Some("track-1"));

        Ok(())
    }

    #[test]
    fn following_is_the_track_that_plays_when_the_current_one_ends()
    -> Result<(), Box<dyn std::error::Error>> {
        for repeat in [RepeatMode::Off, RepeatMode::All, RepeatMode::One] {
            for start in 0..3 {
                let mut queue = queue(3, start)?;
                queue.set_repeat(repeat);
                let following = queue.following().cloned();

                assert_eq!(queue.advance(Advance::EndOfTrack).cloned(), following);
            }
        }

        Ok(())
    }

    #[test]
    fn stops_at_the_end_without_repeat_and_keeps_the_last_track_current()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut queue = queue(3, 2)?;

        assert_eq!(queue.advance(Advance::EndOfTrack), None);
        assert_eq!(queue.advance(Advance::Skip), None);
        assert_eq!(current_title(&queue), Some("track-2"));

        Ok(())
    }

    #[test]
    fn wraps_to_the_first_track_with_repeat_all() -> Result<(), Box<dyn std::error::Error>> {
        for advance in [Advance::EndOfTrack, Advance::Skip] {
            let mut queue = queue(3, 2)?;
            queue.set_repeat(RepeatMode::All);

            let next = queue.advance(advance).map(|track| track.title.clone());

            assert_eq!(next.as_deref(), Some("track-0"));
        }

        Ok(())
    }

    #[test]
    fn repeat_one_replays_the_track_at_end_of_track() -> Result<(), Box<dyn std::error::Error>> {
        let mut queue = queue(3, 1)?;
        queue.set_repeat(RepeatMode::One);

        let next = queue
            .advance(Advance::EndOfTrack)
            .map(|track| track.title.clone());

        assert_eq!(next.as_deref(), Some("track-1"));
        assert_eq!(queue.repeat_mode(), RepeatMode::One);

        Ok(())
    }

    #[test]
    fn repeat_one_skips_to_the_next_track_and_wraps() -> Result<(), Box<dyn std::error::Error>> {
        let mut queue = queue(2, 0)?;
        queue.set_repeat(RepeatMode::One);

        let next = queue
            .advance(Advance::Skip)
            .map(|track| track.title.clone());
        assert_eq!(next.as_deref(), Some("track-1"));

        let wrapped = queue
            .advance(Advance::Skip)
            .map(|track| track.title.clone());
        assert_eq!(wrapped.as_deref(), Some("track-0"));

        Ok(())
    }

    #[test]
    fn previous_restarts_the_track_after_the_threshold() -> Result<(), Box<dyn std::error::Error>> {
        let mut queue = queue(3, 1)?;

        assert_eq!(
            queue.previous(PREVIOUS_RESTART_THRESHOLD),
            Some(Previous::RestartCurrent)
        );
        assert_eq!(current_title(&queue), Some("track-1"));

        Ok(())
    }

    #[test]
    fn previous_moves_back_before_the_threshold() -> Result<(), Box<dyn std::error::Error>> {
        let mut queue = queue(3, 1)?;
        let elapsed = PREVIOUS_RESTART_THRESHOLD.saturating_sub(Duration::from_millis(1));

        assert_eq!(queue.previous(elapsed), Some(Previous::Moved));
        assert_eq!(current_title(&queue), Some("track-0"));

        Ok(())
    }

    #[test]
    fn previous_at_the_first_track_restarts_it_without_repeat()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut queue = queue(3, 0)?;

        assert_eq!(
            queue.previous(Duration::ZERO),
            Some(Previous::RestartCurrent)
        );
        assert_eq!(current_title(&queue), Some("track-0"));

        Ok(())
    }

    #[test]
    fn previous_at_the_first_track_wraps_to_the_last_with_repeat_all()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut queue = queue(3, 0)?;
        queue.set_repeat(RepeatMode::All);

        assert_eq!(queue.previous(Duration::ZERO), Some(Previous::Moved));
        assert_eq!(current_title(&queue), Some("track-2"));

        Ok(())
    }

    #[test]
    fn jumps_forward_and_back_to_a_track_in_the_queue() -> Result<(), Box<dyn std::error::Error>> {
        let mut queue = queue(5, 1)?;

        let jumped = queue
            .jump_to(&TrackId::try_from("track-3")?)
            .map(|track| track.title.clone());
        assert_eq!(jumped.as_deref(), Some("track-3"));
        assert_eq!(upcoming_titles(&queue), ["track-4"]);

        queue.jump_to(&TrackId::try_from("track-0")?);
        assert_eq!(current_title(&queue), Some("track-0"));

        Ok(())
    }

    #[test]
    fn jumping_to_a_repeated_track_prefers_the_copy_still_to_play()
    -> Result<(), Box<dyn std::error::Error>> {
        let names = ["a", "b", "c", "a", "d"];
        let tracks = names.into_iter().map(track).collect::<Result<_, _>>()?;
        let mut queue = PlaybackQueue::new(tracks, 1)?;

        queue.jump_to(&TrackId::try_from("a")?);

        assert_eq!(current_title(&queue), Some("a"));
        assert_eq!(upcoming_titles(&queue), ["d"]);
        Ok(())
    }

    #[test]
    fn jumping_keeps_the_shuffled_order() -> Result<(), Box<dyn std::error::Error>> {
        let mut queue = queue(TRACK_COUNT, 0)?;
        queue.enable_shuffle(SEED);
        let shuffled: Vec<String> = upcoming_titles(&queue)
            .into_iter()
            .map(str::to_owned)
            .collect();
        let target = shuffled
            .get(2)
            .ok_or("shuffled queue has upcoming tracks")?;

        queue.jump_to(&TrackId::try_from(target.as_str())?);

        assert_eq!(current_title(&queue), Some(target.as_str()));
        assert_eq!(upcoming_titles(&queue), shuffled[3..]);

        Ok(())
    }

    #[test]
    fn jumping_to_an_unknown_track_leaves_the_queue_unchanged()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut queue = queue(3, 1)?;

        assert_eq!(queue.jump_to(&TrackId::try_from("elsewhere")?), None);
        assert_eq!(current_title(&queue), Some("track-1"));

        Ok(())
    }
}
