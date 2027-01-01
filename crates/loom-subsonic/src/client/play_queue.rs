use loom_domain::{OpenSubsonicExtension, SavedQueue};
use serde::de::IgnoredAny;

use super::SubsonicClient;
use crate::library::{PlayQueueByIndexPayload, PlayQueuePayload};
use crate::{ErrorCode, SubsonicError};

const SAVE_ENDPOINT: &str = "savePlayQueue";
const SAVE_BY_INDEX_ENDPOINT: &str = "savePlayQueueByIndex";
const LOAD_ENDPOINT: &str = "getPlayQueue";
const LOAD_BY_INDEX_ENDPOINT: &str = "getPlayQueueByIndex";
const ID_PARAM: &str = "id";
const CURRENT_PARAM: &str = "current";
const CURRENT_INDEX_PARAM: &str = "currentIndex";
const POSITION_PARAM: &str = "position";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server rejects
    /// the queue.
    pub fn save_play_queue(&self, queue: &SavedQueue) -> Result<(), SubsonicError> {
        let position = queue.position.as_millis().to_string();
        let index = queue.current().to_string();
        let (endpoint, current) = if self.indexes_queues() {
            (
                SAVE_BY_INDEX_ENDPOINT,
                (CURRENT_INDEX_PARAM, index.as_str()),
            )
        } else {
            let id = queue
                .tracks()
                .get(queue.current())
                .map_or_else(Default::default, |track| track.id.as_ref());
            (SAVE_ENDPOINT, (CURRENT_PARAM, id))
        };
        let parameters: Vec<(&str, &str)> = queue
            .tracks()
            .iter()
            .map(|track| (ID_PARAM, track.id.as_ref()))
            .chain([current, (POSITION_PARAM, &position)])
            .collect();
        self.call::<IgnoredAny>(endpoint, &parameters).map(|_| ())
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server sends an
    /// invalid queue.
    pub fn play_queue(&self) -> Result<Option<SavedQueue>, SubsonicError> {
        let loaded = if self.indexes_queues() {
            self.call::<PlayQueueByIndexPayload>(LOAD_BY_INDEX_ENDPOINT, &[])
                .and_then(PlayQueueByIndexPayload::into_saved)
        } else {
            self.call::<PlayQueuePayload>(LOAD_ENDPOINT, &[])
                .and_then(PlayQueuePayload::into_saved)
        };
        match loaded {
            Err(SubsonicError::Server {
                code: ErrorCode::NotFound,
                ..
            }) => Ok(None),
            loaded => loaded,
        }
    }

    fn indexes_queues(&self) -> bool {
        self.capabilities()
            .supports(OpenSubsonicExtension::IndexBasedQueue)
    }
}
