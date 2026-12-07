use std::time::{SystemTime, UNIX_EPOCH};

use loom_domain::{Submission, TrackId};
use serde::de::IgnoredAny;

use super::SubsonicClient;
use crate::SubsonicError;

const SCROBBLE_ENDPOINT: &str = "scrobble";
const ID_PARAM: &str = "id";
const SUBMISSION_PARAM: &str = "submission";
const TIME_PARAM: &str = "time";
const NOT_SUBMITTED: &str = "false";
const SUBMITTED: &str = "true";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server rejects
    /// the report.
    pub fn scrobble(&self, track: &TrackId, submission: &Submission) -> Result<(), SubsonicError> {
        let id = (ID_PARAM, track.as_ref());
        match submission {
            Submission::NowPlaying => {
                self.call::<IgnoredAny>(SCROBBLE_ENDPOINT, &[id, (SUBMISSION_PARAM, NOT_SUBMITTED)])
            }
            Submission::Played { started_at } => {
                let time = epoch_millis(*started_at).to_string();
                self.call::<IgnoredAny>(
                    SCROBBLE_ENDPOINT,
                    &[id, (SUBMISSION_PARAM, SUBMITTED), (TIME_PARAM, &time)],
                )
            }
        }
        .map(|_| ())
    }
}

fn epoch_millis(time: SystemTime) -> u128 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
