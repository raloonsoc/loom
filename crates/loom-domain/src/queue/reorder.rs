use crate::id::TrackId;
use crate::library::Track;

use super::{PlaybackQueue, ShuffleMode};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueMove {
    pub track: TrackId,
    pub played: usize,
    pub from: usize,
    pub to: usize,
}

impl PlaybackQueue {
    #[must_use]
    pub fn move_upcoming(&mut self, queue_move: &QueueMove) -> bool {
        let &QueueMove {
            ref track,
            played,
            from,
            to,
        } = queue_move;
        let first = self.cursor + 1;
        let upcoming = self.order.len().saturating_sub(first);
        if played != self.cursor || from == to || from >= upcoming || to >= upcoming {
            return false;
        }
        let expected = self
            .order
            .get(first + from)
            .and_then(|&index| self.tracks.get(index))
            .is_some_and(|queued| &queued.id == track);
        if !expected {
            return false;
        }

        let pending = self.pending_manual().len();
        let was_pending = from < pending;
        let pending_without_it = pending - usize::from(was_pending);
        let joins_pending =
            to == 0 || to < pending_without_it || (was_pending && to == pending_without_it);
        let index = self.order.remove(first + from);
        self.order.insert(first + to, index);
        if joins_pending {
            self.manual.insert(index);
        } else {
            self.manual.remove(&index);
        }
        if self.shuffle == ShuffleMode::Off {
            self.adopt_play_order();
        }
        true
    }

    fn adopt_play_order(&mut self) {
        let mut slots: Vec<Option<Track>> = std::mem::take(&mut self.tracks)
            .into_iter()
            .map(Some)
            .collect();
        self.tracks = self
            .order
            .iter()
            .filter_map(|&index| slots.get_mut(index).and_then(Option::take))
            .collect();
        self.manual = self
            .order
            .iter()
            .enumerate()
            .filter(|(_, index)| self.manual.contains(index))
            .map(|(position, _)| position)
            .collect();
        self.order = (0..self.tracks.len()).collect();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::QueueMove;
    use crate::id::TrackId;
    use crate::queue::tests::{SEED, current_title, queue, track, upcoming_titles};
    use crate::queue::{Advance, PlaybackQueue, QueuePlacement, RepeatMode};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const TRACK_COUNT: usize = 8;

    fn request(queue: &PlaybackQueue, from: usize, to: usize) -> Option<QueueMove> {
        Some(QueueMove {
            track: queue.upcoming().nth(from)?.id.clone(),
            played: queue.played().count(),
            from,
            to,
        })
    }

    fn moved(queue: &mut PlaybackQueue, from: usize, to: usize) -> bool {
        request(queue, from, to).is_some_and(|request| queue.move_upcoming(&request))
    }

    fn titles(queue: &PlaybackQueue) -> Vec<String> {
        upcoming_titles(queue)
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    fn all_titles(queue: &PlaybackQueue) -> Vec<String> {
        let mut titles: Vec<String> = queue
            .played()
            .chain(queue.current())
            .chain(queue.upcoming())
            .map(|track| track.title.clone())
            .collect();
        titles.sort_unstable();
        titles
    }

    fn queue_of(names: &[&str], start: usize) -> Result<PlaybackQueue, Box<dyn std::error::Error>> {
        let tracks = names.iter().copied().map(track).collect::<Result<_, _>>()?;
        Ok(PlaybackQueue::new(tracks, start)?)
    }

    #[test]
    fn moving_an_upcoming_track_reorders_only_what_follows() -> TestResult {
        let mut queue = queue(5, 1)?;

        assert!(moved(&mut queue, 2, 0));
        assert_eq!(upcoming_titles(&queue), ["track-4", "track-2", "track-3"]);
        assert!(moved(&mut queue, 0, 2));
        assert_eq!(upcoming_titles(&queue), ["track-2", "track-3", "track-4"]);
        assert_eq!(current_title(&queue), Some("track-1"));
        assert_eq!(queue.played().count(), 1);
        Ok(())
    }

    #[test]
    fn a_move_that_no_longer_matches_the_queue_does_nothing() -> TestResult {
        let mut queue = queue(5, 1)?;
        let stale = request(&queue, 2, 0).ok_or("no track to move")?;
        let wrong_track = QueueMove {
            track: TrackId::try_from("track-2")?,
            ..stale.clone()
        };
        assert!(!queue.move_upcoming(&wrong_track));

        queue.advance(Advance::Skip);
        let before = queue.clone();

        assert!(!queue.move_upcoming(&stale));
        assert_eq!(queue, before);
        Ok(())
    }

    #[test]
    fn a_move_is_stale_after_the_queue_advances_over_repeated_tracks() -> TestResult {
        let mut queue = queue_of(&["x", "a", "a", "a", "b"], 0)?;
        let stale = request(&queue, 0, 3).ok_or("no track to move")?;

        queue.advance(Advance::Skip);

        assert!(!queue.move_upcoming(&stale));
        Ok(())
    }

    #[test]
    fn moves_outside_the_upcoming_tracks_do_nothing() -> TestResult {
        let mut queue = queue(4, 1)?;
        let request = request(&queue, 0, 1).ok_or("no track to move")?;

        for (from, to) in [(0, 0), (0, 2), (2, 0)] {
            let outside = QueueMove {
                from,
                to,
                ..request.clone()
            };
            assert!(!queue.move_upcoming(&outside), "{from} to {to}");
        }
        assert!(!PlaybackQueue::default().move_upcoming(&request));
        Ok(())
    }

    #[test]
    fn moving_one_copy_of_a_repeated_track_leaves_the_other_in_place() -> TestResult {
        let mut queue = queue_of(&["x", "a", "b", "a", "c"], 0)?;

        assert!(moved(&mut queue, 2, 3));

        assert_eq!(upcoming_titles(&queue), ["a", "b", "c", "a"]);
        Ok(())
    }

    #[test]
    fn a_moved_order_survives_shuffling_and_unshuffling() -> TestResult {
        let mut queue = queue(5, 1)?;
        assert!(moved(&mut queue, 2, 1));
        let arranged = titles(&queue);

        queue.enable_shuffle(SEED);
        queue.disable_shuffle();

        assert_eq!(current_title(&queue), Some("track-1"));
        assert_eq!(titles(&queue), arranged);
        Ok(())
    }

    #[test]
    fn turning_shuffle_off_after_moves_keeps_every_track_exactly_once() -> TestResult {
        let mut queue = queue(TRACK_COUNT, 2)?;
        queue.enable_shuffle(SEED);
        let expected = all_titles(&queue);
        assert!(moved(&mut queue, 4, 0));
        let first = titles(&queue).first().cloned().ok_or("nothing upcoming")?;
        assert!(moved(&mut queue, 2, 5));

        queue.disable_shuffle();

        assert_eq!(all_titles(&queue), expected);
        assert_eq!(titles(&queue).first(), Some(&first));
        Ok(())
    }

    #[test]
    fn a_track_moved_to_the_first_place_is_added_by_hand() -> TestResult {
        let mut queue = queue(4, 0)?;
        assert!(moved(&mut queue, 2, 0));

        queue.insert(vec![track("a")?], QueuePlacement::Last);

        assert_eq!(
            upcoming_titles(&queue),
            ["track-3", "a", "track-1", "track-2"]
        );
        Ok(())
    }

    #[test]
    fn a_track_moved_among_those_added_by_hand_joins_them() -> TestResult {
        let mut queue = queue(4, 0)?;
        queue.insert(vec![track("a")?, track("b")?], QueuePlacement::Last);
        assert!(moved(&mut queue, 3, 1));

        queue.insert(vec![track("c")?], QueuePlacement::Last);

        assert_eq!(
            upcoming_titles(&queue),
            ["a", "track-2", "b", "c", "track-1", "track-3"]
        );
        Ok(())
    }

    #[test]
    fn a_track_added_by_hand_moved_below_the_rest_stops_being_next_in_line() -> TestResult {
        let mut queue = queue(4, 0)?;
        queue.insert(vec![track("a")?, track("b")?], QueuePlacement::Last);
        assert!(moved(&mut queue, 0, 2));

        queue.insert(vec![track("c")?], QueuePlacement::Last);

        assert_eq!(
            upcoming_titles(&queue),
            ["b", "c", "track-1", "a", "track-2", "track-3"]
        );
        Ok(())
    }

    #[test]
    fn a_track_moved_right_after_those_added_by_hand_stays_outside_them() -> TestResult {
        let mut queue = queue(4, 0)?;
        queue.insert(vec![track("a")?], QueuePlacement::Last);
        assert!(moved(&mut queue, 3, 1));

        queue.insert(vec![track("c")?], QueuePlacement::Last);

        assert_eq!(
            upcoming_titles(&queue),
            ["a", "c", "track-3", "track-1", "track-2"]
        );
        Ok(())
    }

    #[test]
    fn a_moved_order_is_saved_and_restored() -> TestResult {
        let mut queue = queue(5, 1)?;
        queue.set_repeat(RepeatMode::All);
        assert!(moved(&mut queue, 2, 0));

        let saved = queue.saved(Duration::ZERO).ok_or("nothing saved")?;
        let restored = PlaybackQueue::from(saved);

        assert_eq!(current_title(&restored), Some("track-1"));
        assert_eq!(
            upcoming_titles(&restored),
            ["track-4", "track-2", "track-3"]
        );
        Ok(())
    }
}
