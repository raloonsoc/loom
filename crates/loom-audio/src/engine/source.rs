use std::{io::Read, time::Duration};

use loom_domain::{StreamQuality, Track};

use crate::StreamError;

pub struct OpenedTrack {
    pub reader: Box<dyn Read + Send>,
    pub starts_at: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rendition {
    #[default]
    Preferred,
    Compatible,
}

pub trait TrackSource: Send + Sync {
    /// # Errors
    ///
    /// Returns [`StreamError`] when the track cannot be streamed.
    fn open(
        &self,
        track: &Track,
        position: Duration,
        quality: StreamQuality,
        rendition: Rendition,
    ) -> Result<OpenedTrack, StreamError>;
}
