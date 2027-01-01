use crate::MediaSessionPort;
use crate::SystemMedia;
use loom_cache::CoverArtStore;
use loom_domain::NowPlaying;
use loom_os::{RequestSender, request_channel};
use std::fs::{self, File};
use std::io;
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
    _covers: TemporaryCovers,
}

pub struct TemporaryCovers {
    path: PathBuf,
}

impl Default for TemporaryCovers {
    fn default() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);

        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        Self {
            path: std::env::temp_dir().join(format!(
                "{COVERS_DIRECTORY_PREFIX}-{}-{unique}",
                std::process::id()
            )),
        }
    }
}

impl TemporaryCovers {
    #[must_use]
    pub fn open(&self) -> Arc<CoverArtStore> {
        Arc::new(CoverArtStore::new(self.path.clone()))
    }

    /// # Errors
    ///
    /// Returns an error when a file cannot be listed or written.
    pub fn rewrite(&self, change: impl Fn(&File) -> io::Result<()>) -> io::Result<usize> {
        let mut changed = 0;
        for server in fs::read_dir(&self.path)? {
            for cover in fs::read_dir(server?.path())? {
                change(&File::options().write(true).open(cover?.path())?)?;
                changed += 1;
            }
        }
        Ok(changed)
    }
}

impl Drop for TemporaryCovers {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[must_use]
pub fn fake_media() -> (SystemMedia, MediaProbe) {
    let covers = TemporaryCovers::default();
    let artwork = covers.open();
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
        _covers: covers,
    };
    (media, probe)
}
