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
        let (track_slot, order_slot) = match placement {
            QueuePlacement::Next => (playing + 1, self.cursor + 1),
            QueuePlacement::Last => (self.tracks.len(), self.order.len()),
        };
        let added = tracks.len();
        self.tracks.splice(track_slot..track_slot, tracks);
        for index in &mut self.order {
            if *index >= track_slot {
                *index += added;
            }
        }
        self.order
            .splice(order_slot..order_slot, track_slot..track_slot + added);
    }
}

#[cfg(test)]
mod tests {
    use super::QueuePlacement;
    use crate::queue::tests::{SEED, current_title, queue, track, upcoming_titles};
    use crate::queue::{Advance, PlaybackQueue};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn extra(names: &[&str]) -> Result<Vec<crate::library::Track>, crate::id::IdError> {
        names.iter().map(|name| track(name)).collect()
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
    fn add_to_queue_puts_the_tracks_at_the_end() -> TestResult {
        let mut queue = queue(4, 1)?;

        queue.insert(extra(&["a", "b"])?, QueuePlacement::Last);

        assert_eq!(current_title(&queue), Some("track-1"));
        assert_eq!(
            upcoming_titles(&queue),
            vec!["track-2", "track-3", "a", "b"]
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
    fn add_to_queue_with_shuffle_plays_the_tracks_last() -> TestResult {
        let mut queue = queue(6, 2)?;
        queue.enable_shuffle(SEED);

        queue.insert(extra(&["a"])?, QueuePlacement::Last);

        assert_eq!(upcoming_titles(&queue).last(), Some(&"a"));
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
}
