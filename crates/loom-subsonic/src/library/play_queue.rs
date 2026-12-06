use std::time::Duration;

use loom_domain::{SavedQueue, Track};
use serde::Deserialize;

use super::SongPayload;
use crate::SubsonicError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PlayQueuePayload {
    play_queue: Option<ClassicQueue>,
}

#[derive(Debug, Deserialize)]
struct ClassicQueue {
    #[serde(default)]
    entry: Vec<SongPayload>,
    current: Option<String>,
    #[serde(default)]
    position: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PlayQueueByIndexPayload {
    play_queue_by_index: Option<IndexedQueue>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndexedQueue {
    #[serde(default)]
    entry: Vec<SongPayload>,
    current_index: Option<usize>,
    #[serde(default)]
    position: u64,
}

impl PlayQueuePayload {
    pub(crate) fn into_saved(self) -> Result<Option<SavedQueue>, SubsonicError> {
        let Some(ClassicQueue {
            entry,
            current,
            position,
        }) = self.play_queue
        else {
            return Ok(None);
        };
        let tracks = tracks(entry)?;
        let current = current
            .and_then(|id| tracks.iter().position(|track| track.id.as_ref() == id))
            .unwrap_or_default();
        saved(tracks, current, position)
    }
}

impl PlayQueueByIndexPayload {
    pub(crate) fn into_saved(self) -> Result<Option<SavedQueue>, SubsonicError> {
        let Some(IndexedQueue {
            entry,
            current_index,
            position,
        }) = self.play_queue_by_index
        else {
            return Ok(None);
        };
        saved(tracks(entry)?, current_index.unwrap_or_default(), position)
    }
}

fn tracks(entry: Vec<SongPayload>) -> Result<Vec<Track>, SubsonicError> {
    entry.into_iter().map(Track::try_from).collect()
}

fn saved(
    tracks: Vec<Track>,
    current: usize,
    position_millis: u64,
) -> Result<Option<SavedQueue>, SubsonicError> {
    if tracks.is_empty() {
        return Ok(None);
    }
    Ok(Some(SavedQueue::new(
        tracks,
        current,
        Duration::from_millis(position_millis),
    )?))
}
