use jiff::Timestamp;

use crate::id::{AlbumId, ShareId, TrackId};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ShareTarget {
    Track(TrackId),
    Album(AlbumId),
}

impl AsRef<str> for ShareTarget {
    fn as_ref(&self) -> &str {
        match self {
            Self::Track(id) => id.as_ref(),
            Self::Album(id) => id.as_ref(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Share {
    pub id: ShareId,
    pub url: String,
    pub description: Option<String>,
    pub created: Option<Timestamp>,
    pub expires: Option<Timestamp>,
    pub visits: u32,
}
