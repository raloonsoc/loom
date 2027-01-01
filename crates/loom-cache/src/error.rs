use std::num::TryFromIntError;

use loom_domain::{
    IdError, InvalidLoudness, InvalidPanelShare, ServerUrlError, UnknownCredentialKind,
    UnknownListenEnd, UnknownSetting, VolumeError,
};
use thiserror::Error;

use crate::password_store::CredentialStoreError;

#[derive(Debug, Error)]
pub enum CacheError {
    #[error("sqlite operation failed")]
    Sqlite(#[from] rusqlite::Error),
    #[error("database schema version {found} is newer than supported version {supported}")]
    NewerSchema { found: u32, supported: u32 },
    #[error("stored row is invalid")]
    InvalidRow(#[from] InvalidRow),
    #[error(transparent)]
    CredentialStore(#[from] CredentialStoreError),
    #[error("cover art file operation failed")]
    CoverArt(#[from] std::io::Error),
    #[error("playlist order file operation failed")]
    PlaylistSort(#[source] std::io::Error),
}

#[derive(Debug, Error)]
pub enum InvalidRow {
    #[error("stored identifier is invalid")]
    Identifier(#[from] IdError),
    #[error("stored server URL is invalid")]
    ServerUrl(#[from] ServerUrlError),
    #[error("stored credential kind is invalid")]
    CredentialKind(#[from] UnknownCredentialKind),
    #[error("stored setting is invalid")]
    Setting(#[from] UnknownSetting),
    #[error("stored volume is invalid")]
    Volume(#[from] VolumeError),
    #[error("stored preamp is invalid")]
    Loudness(#[from] InvalidLoudness),
    #[error("stored panel share is invalid")]
    PanelShare(#[from] InvalidPanelShare),
    #[error("stored timestamp is invalid")]
    Timestamp(#[from] TryFromIntError),
    #[error("stored listen ending is invalid")]
    ListenEnd(#[from] UnknownListenEnd),
}

#[cfg(test)]
mod tests {
    use super::CacheError;

    #[test]
    fn newer_schema_message_reports_both_versions() {
        let error = CacheError::NewerSchema {
            found: 9,
            supported: 2,
        };

        let message = error.to_string();

        assert!(message.contains('9'));
        assert!(message.contains('2'));
    }
}
