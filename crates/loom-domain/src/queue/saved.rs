use std::time::Duration;

use crate::library::Track;

use super::{PlaybackQueue, QueueError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedQueue {
    tracks: Vec<Track>,
    current: usize,
    pub position: Duration,
}

impl SavedQueue {
    /// # Errors
    ///
    /// Returns [`QueueError::StartOutOfRange`] when `current` does not index a track in `tracks`.
    pub fn new(tracks: Vec<Track>, current: usize, position: Duration) -> Result<Self, QueueError> {
        if current >= tracks.len() {
            return Err(QueueError::StartOutOfRange {
                start: current,
                len: tracks.len(),
            });
        }
        Ok(Self {
            tracks,
            current,
            position,
        })
    }

    #[must_use]
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    #[must_use]
    pub fn current(&self) -> usize {
        self.current
    }
}

impl PlaybackQueue {
    #[must_use]
    pub fn saved(&self, position: Duration) -> Option<SavedQueue> {
        let tracks = self
            .order
            .iter()
            .filter_map(|&index| self.tracks.get(index).cloned())
            .collect();
        SavedQueue::new(tracks, self.cursor, position).ok()
    }
}

impl From<SavedQueue> for PlaybackQueue {
    fn from(saved: SavedQueue) -> Self {
        Self {
            order: (0..saved.tracks.len()).collect(),
            tracks: saved.tracks,
            cursor: saved.current,
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::SavedQueue;
    use crate::queue::tests::{SEED, current_title, queue, track, upcoming_titles};
    use crate::queue::{Advance, PlaybackQueue, QueueError};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const POSITION: Duration = Duration::from_secs(135);

    #[test]
    fn saving_keeps_the_play_order_the_current_track_and_the_position() -> TestResult {
        let mut queue = queue(5, 0)?;
        queue.enable_shuffle(SEED);
        queue.advance(Advance::Skip);
        let mut expected: Vec<&str> = vec![current_title(&queue).ok_or("no current")?];
        expected.extend(upcoming_titles(&queue));

        let saved = queue.saved(POSITION).ok_or("nothing saved")?;

        let titles: Vec<&str> = saved
            .tracks()
            .iter()
            .skip(saved.current())
            .map(|track| track.title.as_str())
            .collect();
        assert_eq!(titles, expected);
        assert_eq!(saved.current(), 1);
        assert_eq!(saved.position, POSITION);
        Ok(())
    }

    #[test]
    fn restoring_resumes_the_same_track_in_the_same_order() -> TestResult {
        let saved = SavedQueue::new(
            vec![track("a")?, track("b")?, track("a")?, track("c")?],
            2,
            POSITION,
        )?;

        let restored = PlaybackQueue::from(saved);

        assert_eq!(current_title(&restored), Some("a"));
        assert_eq!(upcoming_titles(&restored), vec!["c"]);
        Ok(())
    }

    #[test]
    fn an_empty_queue_saves_nothing() {
        assert_eq!(PlaybackQueue::default().saved(POSITION), None);
    }

    #[test]
    fn rejects_a_current_index_outside_the_tracks() -> TestResult {
        assert_eq!(
            SavedQueue::new(vec![track("a")?], 1, POSITION),
            Err(QueueError::StartOutOfRange { start: 1, len: 1 })
        );
        Ok(())
    }
}
