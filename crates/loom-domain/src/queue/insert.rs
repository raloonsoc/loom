use crate::library::Track;

use super::PlaybackQueue;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QueuePlacement {
    Next,
    Last,
}

impl PlaybackQueue {
    pub fn insert(&mut self, tracks: Vec<Track>, placement: QueuePlacement) {
        if tracks.is_empty() {
            return;
        }
        let Some(&playing) = self.order.get(self.cursor) else {
            self.order = (0..tracks.len()).collect();
            self.tracks = tracks;
            self.cursor = 0;
            return;
        };
        let pending = self.pending_manual();
        let (track_slot, order_slot) = match placement {
            QueuePlacement::Next => (playing + 1, self.cursor + 1),
            QueuePlacement::Last => (
                pending.last().unwrap_or(&playing) + 1,
                self.cursor + 1 + pending.len(),
            ),
        };
        let added = tracks.len();
        self.tracks.splice(track_slot..track_slot, tracks);
        let shifted = |index: usize| {
            if index >= track_slot {
                index + added
            } else {
                index
            }
        };
        for index in &mut self.order {
            *index = shifted(*index);
        }
        let inserted = track_slot..track_slot + added;
        self.manual = self
            .manual
            .iter()
            .map(|&index| shifted(index))
            .chain(inserted.clone())
            .collect();
        self.order.splice(order_slot..order_slot, inserted);
    }

    pub(super) fn pending_manual(&self) -> &[usize] {
        let upcoming = self.order.get(self.cursor + 1..).unwrap_or_default();
        let pending = upcoming
            .iter()
            .take_while(|index| self.manual.contains(index))
            .count();
        &upcoming[..pending]
    }

    pub(super) fn move_back_to(&mut self, target: usize) {
        self.cursor = target;
        if let Some(upcoming) = self.order.get_mut(target + 1..) {
            upcoming.sort_by_key(|index| !self.manual.contains(index));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::QueuePlacement;
    use crate::id::TrackId;
    use crate::queue::tests::{SEED, current_title, queue, track, upcoming_titles};
    use crate::queue::{Advance, PlaybackQueue, Previous, RepeatMode};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn extra(names: &[&str]) -> Result<Vec<crate::library::Track>, crate::id::IdError> {
        names.iter().map(|name| track(name)).collect()
    }

    fn owned_upcoming(queue: &PlaybackQueue) -> Vec<String> {
        upcoming_titles(queue)
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    fn queue_with_manual_tracks() -> Result<PlaybackQueue, Box<dyn std::error::Error>> {
        let mut queue = queue(3, 0)?;
        queue.insert(extra(&["a"])?, QueuePlacement::Last);
        queue.insert(extra(&["b"])?, QueuePlacement::Last);
        queue.insert(extra(&["c"])?, QueuePlacement::Next);
        Ok(queue)
    }

    #[test]
    fn play_next_puts_the_tracks_right_after_the_current_one() -> TestResult {
        let mut queue = queue(4, 1)?;

        queue.insert(extra(&["a", "b"])?, QueuePlacement::Next);

        assert_eq!(current_title(&queue), Some("track-1"));
        assert_eq!(
            upcoming_titles(&queue),
            vec!["a", "b", "track-2", "track-3"]
        );
        Ok(())
    }

    #[test]
    fn add_to_queue_puts_the_tracks_before_the_rest_of_the_album() -> TestResult {
        let mut queue = queue(4, 1)?;

        queue.insert(extra(&["a", "b"])?, QueuePlacement::Last);

        assert_eq!(current_title(&queue), Some("track-1"));
        assert_eq!(
            upcoming_titles(&queue),
            vec!["a", "b", "track-2", "track-3"]
        );
        Ok(())
    }

    #[test]
    fn play_next_with_shuffle_plays_the_tracks_next_and_keeps_them_after_unshuffling() -> TestResult
    {
        let mut queue = queue(6, 2)?;
        queue.enable_shuffle(SEED);
        let shuffled: Vec<String> = upcoming_titles(&queue)
            .into_iter()
            .map(str::to_owned)
            .collect();

        queue.insert(extra(&["a"])?, QueuePlacement::Next);

        let mut expected = vec!["a".to_owned()];
        expected.extend(shuffled);
        assert_eq!(upcoming_titles(&queue), expected);
        queue.disable_shuffle();
        assert_eq!(current_title(&queue), Some("track-2"));
        assert_eq!(
            upcoming_titles(&queue),
            vec!["a", "track-3", "track-4", "track-5"]
        );
        Ok(())
    }

    #[test]
    fn add_to_queue_with_shuffle_plays_the_tracks_before_the_shuffled_ones() -> TestResult {
        let mut queue = queue(6, 2)?;
        queue.enable_shuffle(SEED);
        let shuffled = owned_upcoming(&queue);

        queue.insert(extra(&["a"])?, QueuePlacement::Last);
        queue.insert(extra(&["b"])?, QueuePlacement::Last);

        assert_eq!(upcoming_titles(&queue)[..2], ["a", "b"]);
        assert_eq!(upcoming_titles(&queue)[2..], shuffled);
        assert_eq!(current_title(&queue), Some("track-2"));
        Ok(())
    }

    #[test]
    fn inserted_tracks_play_in_turn() -> TestResult {
        let mut queue = queue(3, 0)?;

        queue.insert(extra(&["a"])?, QueuePlacement::Next);

        assert_eq!(
            queue
                .advance(Advance::Skip)
                .map(|track| track.title.clone()),
            Some("a".to_owned())
        );
        assert_eq!(
            queue
                .advance(Advance::Skip)
                .map(|track| track.title.clone()),
            Some("track-1".to_owned())
        );
        Ok(())
    }

    #[test]
    fn inserting_into_an_empty_queue_starts_from_the_first_inserted_track() -> TestResult {
        let mut queue = PlaybackQueue::default();

        queue.insert(extra(&["a", "b"])?, QueuePlacement::Last);

        assert_eq!(current_title(&queue), Some("a"));
        assert_eq!(upcoming_titles(&queue), vec!["b"]);
        Ok(())
    }

    #[test]
    fn manual_tracks_play_before_the_album_which_then_continues() -> TestResult {
        let mut queue = queue_with_manual_tracks()?;
        assert_eq!(
            upcoming_titles(&queue),
            ["c", "a", "b", "track-1", "track-2"]
        );

        for expected in ["c", "a", "b", "track-1", "track-2"] {
            queue.advance(Advance::EndOfTrack);
            assert_eq!(current_title(&queue), Some(expected));
        }
        Ok(())
    }

    #[test]
    fn add_to_queue_follows_only_the_manual_tracks_still_pending() -> TestResult {
        let mut queue = queue_with_manual_tracks()?;
        queue.advance(Advance::Skip);
        queue.set_repeat(RepeatMode::One);
        queue.advance(Advance::EndOfTrack);

        queue.insert(extra(&["d"])?, QueuePlacement::Last);

        assert_eq!(
            upcoming_titles(&queue),
            ["a", "b", "d", "track-1", "track-2"]
        );
        queue.jump_to(&TrackId::try_from("track-1")?);
        queue.insert(extra(&["e"])?, QueuePlacement::Last);
        assert_eq!(upcoming_titles(&queue), ["e", "track-2"]);
        Ok(())
    }

    #[test]
    fn previous_from_a_manual_track_makes_it_pending_again() -> TestResult {
        let mut queue = queue_with_manual_tracks()?;
        for _ in 0..3 {
            queue.advance(Advance::Skip);
        }

        assert_eq!(queue.previous(Duration::ZERO), Some(Previous::Moved));
        queue.insert(extra(&["d"])?, QueuePlacement::Last);

        assert_eq!(current_title(&queue), Some("a"));
        assert_eq!(upcoming_titles(&queue), ["b", "d", "track-1", "track-2"]);
        Ok(())
    }

    #[test]
    fn going_back_from_an_album_track_keeps_pending_manual_tracks_next() -> TestResult {
        let mut stepped = queue(4, 2)?;
        stepped.insert(extra(&["a", "b"])?, QueuePlacement::Last);
        let mut jumped = stepped.clone();

        stepped.previous(Duration::ZERO);
        jumped.jump_to(&TrackId::try_from("track-0")?);

        assert_eq!(current_title(&stepped), Some("track-1"));
        assert_eq!(upcoming_titles(&stepped), ["a", "b", "track-2", "track-3"]);
        assert_eq!(current_title(&jumped), Some("track-0"));
        assert_eq!(
            upcoming_titles(&jumped),
            ["a", "b", "track-1", "track-2", "track-3"]
        );
        Ok(())
    }

    #[test]
    fn previous_wrapping_to_the_last_track_keeps_pending_manual_tracks_next() -> TestResult {
        let mut queue = queue(3, 0)?;
        queue.set_repeat(RepeatMode::All);
        queue.insert(extra(&["a", "b"])?, QueuePlacement::Last);

        assert_eq!(queue.previous(Duration::ZERO), Some(Previous::Moved));

        assert_eq!(current_title(&queue), Some("track-2"));
        assert_eq!(upcoming_titles(&queue), ["a", "b"]);
        Ok(())
    }

    #[test]
    fn manual_tracks_already_played_are_not_pending_after_repeat_all_wraps() -> TestResult {
        let mut queue = queue(2, 0)?;
        queue.set_repeat(RepeatMode::All);
        queue.insert(extra(&["a"])?, QueuePlacement::Last);
        for _ in 0..3 {
            queue.advance(Advance::EndOfTrack);
        }

        queue.insert(extra(&["b"])?, QueuePlacement::Last);

        assert_eq!(current_title(&queue), Some("track-0"));
        assert_eq!(upcoming_titles(&queue), ["b", "a", "track-1"]);
        Ok(())
    }

    #[test]
    fn toggling_shuffle_keeps_pending_manual_tracks_next_in_order() -> TestResult {
        let mut queue = queue(6, 2)?;
        queue.insert(extra(&["a", "b"])?, QueuePlacement::Last);
        queue.previous(Duration::ZERO);

        queue.enable_shuffle(SEED);

        assert_eq!(current_title(&queue), Some("track-1"));
        assert_eq!(upcoming_titles(&queue)[..2], ["a", "b"]);
        assert_eq!(queue.upcoming().count(), 7);
        queue.disable_shuffle();
        assert_eq!(current_title(&queue), Some("track-1"));
        assert_eq!(
            upcoming_titles(&queue),
            ["a", "b", "track-2", "track-3", "track-4", "track-5"]
        );
        Ok(())
    }

    #[test]
    fn unshuffling_on_another_track_keeps_pending_manual_tracks_next() -> TestResult {
        let mut queue = queue(6, 0)?;
        queue.enable_shuffle(SEED);
        queue.insert(extra(&["a", "b"])?, QueuePlacement::Last);
        queue.advance(Advance::Skip);

        queue.disable_shuffle();

        assert_eq!(current_title(&queue), Some("a"));
        assert_eq!(
            upcoming_titles(&queue),
            ["b", "track-1", "track-2", "track-3", "track-4", "track-5"]
        );
        Ok(())
    }

    #[test]
    fn manual_tracks_already_played_are_not_pending_after_shuffling() -> TestResult {
        let mut queue = queue(1, 0)?;
        queue.insert(extra(&["a"])?, QueuePlacement::Last);
        queue.advance(Advance::Skip);
        queue.previous(Duration::ZERO);
        queue.insert(extra(&["b"])?, QueuePlacement::Last);
        queue.advance(Advance::Skip);
        queue.advance(Advance::Skip);

        queue.enable_shuffle(SEED);
        queue.insert(extra(&["c"])?, QueuePlacement::Last);

        assert_eq!(current_title(&queue), Some("b"));
        assert_eq!(upcoming_titles(&queue).first(), Some(&"c"));
        Ok(())
    }
}
