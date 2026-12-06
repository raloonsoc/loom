use std::sync::Arc;
use std::sync::mpsc::Receiver;

use loom_cache::CoverArtStore;
use loom_domain::{MediaControlRequest, NowPlaying};
use loom_os::MediaSession;

pub struct SystemMedia {
    pub session: Box<dyn MediaSessionPort>,
    pub requests: Receiver<MediaControlRequest>,
    pub artwork: Arc<CoverArtStore>,
}

pub trait MediaSessionPort {
    fn publish(&mut self, now: &NowPlaying);

    fn clear(&mut self);
}

impl MediaSessionPort for MediaSession {
    fn publish(&mut self, now: &NowPlaying) {
        MediaSession::publish(self, now);
    }

    fn clear(&mut self) {
        MediaSession::clear(self);
    }
}
