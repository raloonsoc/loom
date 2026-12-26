use crate::MediaSessionPort;
use crate::SystemMedia;
use loom_cache::CoverArtStore;
use loom_domain::NowPlaying;
use loom_os::{RequestSender, request_channel};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

const COVERS_DIRECTORY_PREFIX: &str = "loom-ui-covers";

#[derive(Clone, Default)]
pub struct PublishedMedia(Arc<Mutex<Vec<Option<NowPlaying>>>>);

impl PublishedMedia {
    pub fn updates(&self) -> Vec<Option<NowPlaying>> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn record(&self, update: Option<NowPlaying>) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(update);
    }
}

struct FakeMediaSession(PublishedMedia);

impl MediaSessionPort for FakeMediaSession {
    fn publish(&mut self, now: &NowPlaying) {
        self.0.record(Some(now.clone()));
    }

    fn clear(&mut self) {
        self.0.record(None);
    }
}

pub struct MediaProbe {
    pub published: PublishedMedia,
    pub requests: RequestSender,
    pub artwork: Arc<CoverArtStore>,
    covers_directory: PathBuf,
}

impl Drop for MediaProbe {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.covers_directory);
    }
}

pub fn fake_media() -> (SystemMedia, MediaProbe) {
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
    let covers_directory = std::env::temp_dir().join(format!(
        "{COVERS_DIRECTORY_PREFIX}-{}-{unique}",
        std::process::id()
    ));
    let artwork = Arc::new(CoverArtStore::new(covers_directory.clone()));
    let published = PublishedMedia::default();
    let (requests, receiver) = request_channel();
    let media = SystemMedia {
        session: Box::new(FakeMediaSession(published.clone())),
        requests: receiver,
        artwork: Arc::clone(&artwork),
    };
    let probe = MediaProbe {
        published,
        requests,
        artwork,
        covers_directory,
    };
    (media, probe)
}
