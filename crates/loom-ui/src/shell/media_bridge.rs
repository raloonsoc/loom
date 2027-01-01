use std::cell::RefCell;
use std::collections::HashMap;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use loom_cache::{CoverArtStore, CoverKey, Freshness};
use loom_domain::{CoverArtId, MediaControlRequest, NowPlaying, PlaybackState, ServerId, Track};
use loom_os::{MediaSession, request_channel};
use rune::WindowHandle;

use super::Shell;
use super::screen::{LibraryContent, Screen};
use crate::background::{Background, Change, Task};
use crate::{MediaSessionPort, MusicLibrary, SystemMedia};

pub(in crate::shell) const MEDIA_POLL_INTERVAL: Duration = Duration::from_millis(50);
const MEDIA_REQUESTS_TASK: &str = "loom-media-requests";
const MEDIA_ARTWORK_TASK: &str = "loom-media-artwork";
const ARTWORK_FETCH_SIZE: NonZeroU32 = match NonZeroU32::new(600) {
    Some(size) => size,
    None => NonZeroU32::MIN,
};

pub enum MediaSource {
    Native(Arc<CoverArtStore>),
    Prepared(SystemMedia),
}

#[derive(Clone, Default)]
pub(super) struct NativeMedia(Rc<RefCell<Option<MediaSession>>>);

impl NativeMedia {
    pub(super) fn release(&self) {
        self.0.take();
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.0.borrow().is_none()
    }
}

impl MediaSessionPort for NativeMedia {
    fn publish(&mut self, now: &NowPlaying) {
        if let Some(session) = self.0.borrow_mut().as_mut() {
            session.publish(now);
        }
    }

    fn clear(&mut self) {
        if let Some(session) = self.0.borrow_mut().as_mut() {
            session.clear();
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::shell) struct MediaUpdate {
    pub(in crate::shell) track: Track,
    pub(in crate::shell) state: PlaybackState,
    pub(in crate::shell) position: Duration,
}

struct ArtworkSource {
    server: ServerId,
    library: Arc<dyn MusicLibrary>,
}

enum Artwork {
    Fetching,
    Stored(PathBuf),
    Unavailable,
}

pub(super) struct MediaBridge {
    session: Box<dyn MediaSessionPort>,
    store: Arc<CoverArtStore>,
    source: Option<ArtworkSource>,
    artwork: HashMap<CoverArtId, Artwork>,
    playing: Option<MediaUpdate>,
    requests: Option<Task>,
}

impl MediaBridge {
    pub(super) fn new(session: Box<dyn MediaSessionPort>, store: Arc<CoverArtStore>) -> Self {
        Self {
            session,
            store,
            source: None,
            artwork: HashMap::new(),
            playing: None,
            requests: None,
        }
    }

    pub(super) fn connect(&mut self, server: ServerId, library: Arc<dyn MusicLibrary>) {
        self.source = Some(ArtworkSource { server, library });
        self.artwork.clear();
        self.playing = None;
        self.session.clear();
    }

    pub(super) fn show(&mut self, update: Option<MediaUpdate>, background: &Background<Shell>) {
        self.playing = update;
        self.publish(background);
    }

    fn publish(&mut self, background: &Background<Shell>) {
        let Some(update) = self.playing.clone() else {
            self.session.clear();
            return;
        };
        let artwork = update
            .track
            .cover_art
            .as_ref()
            .and_then(|cover| self.artwork_path(cover, background));
        let MediaUpdate {
            track,
            state,
            position,
        } = update;
        self.session.publish(&NowPlaying {
            title: track.title,
            artist: track.artists.display,
            album: track.album,
            duration: track.duration,
            position,
            state,
            artwork,
        });
    }

    fn artwork_path(
        &mut self,
        cover: &CoverArtId,
        background: &Background<Shell>,
    ) -> Option<PathBuf> {
        match self.artwork.get(cover) {
            Some(Artwork::Stored(path)) => return Some(path.clone()),
            Some(Artwork::Fetching | Artwork::Unavailable) => return None,
            None => {}
        }
        let source = self.source.as_ref()?;
        self.artwork.insert(cover.clone(), Artwork::Fetching);
        let store = Arc::clone(&self.store);
        let server = source.server.clone();
        let stored_server = server.clone();
        let library = Arc::clone(&source.library);
        let stored_cover = cover.clone();
        let fetched = cover.clone();
        let scheduled = background.run(
            MEDIA_ARTWORK_TASK,
            move || store_artwork(&store, &server, library.as_ref(), &fetched),
            move |shell, artwork, _| {
                shell.apply_media_artwork(&stored_server, &stored_cover, artwork);
                Change::Silent
            },
        );
        match scheduled {
            Ok(task) => task.detach(),
            Err(error) => {
                tracing::warn!(
                    %error,
                    cover_art_id = %cover,
                    "could not fetch the artwork for the system media controls"
                );
                self.artwork.insert(cover.clone(), Artwork::Unavailable);
            }
        }
        None
    }
}

impl Shell {
    pub(super) fn install_media(&mut self, media: SystemMedia) {
        let SystemMedia {
            session,
            requests,
            artwork,
        } = media;
        self.media = Some(MediaBridge::new(session, artwork));
        self.listen_media_requests(requests);
    }

    pub(super) fn attach_window(&mut self, window: WindowHandle) {
        let first = self.window.is_none();
        self.window = Some(window);
        if first {
            tracing::info!("main window opened");
        }
        self.start_system_media();
    }

    pub(in crate::shell) fn release_window(&mut self) {
        self.native_media.release();
        self.media = None;
        self.window = None;
    }

    fn start_system_media(&mut self) {
        let Some(artwork) = self.artwork.clone() else {
            return;
        };
        self.media = None;
        let (sender, requests) = request_channel();
        let session =
            match self.with_native_window(|handle| MediaSession::new(handle.as_raw(), sender)) {
                Ok(session) => session,
                Err(error) => {
                    tracing::warn!(
                        %error,
                        "the window handle is unavailable for the system media controls"
                    );
                    MediaSession::disabled()
                }
            };
        self.native_media.0.replace(Some(session));
        let media = SystemMedia {
            session: Box::new(self.native_media.clone()),
            requests,
            artwork,
        };
        self.install_media(media);
        self.connect_media();
        self.media_changed();
    }

    pub(in crate::shell) fn connect_media(&mut self) {
        let Some((server, library)) = self.media_connection() else {
            return;
        };
        if let Some(media) = self.media.as_mut() {
            media.connect(server, library);
        }
    }

    fn media_connection(&self) -> Option<(ServerId, Arc<dyn MusicLibrary>)> {
        let Screen::Library {
            server,
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return None;
        };
        Some((server.id.clone(), Arc::clone(&browser.library)))
    }

    fn listen_media_requests(&mut self, receiver: Receiver<MediaControlRequest>) {
        let mut receiver = Some(receiver);
        let task = self.background.run_after_when(
            MEDIA_REQUESTS_TASK,
            MEDIA_POLL_INTERVAL,
            move || {
                let (requests, open) = drain(receiver.as_ref()?);
                if requests.is_empty() && open {
                    return None;
                }
                let receiver = open.then(|| receiver.take()).flatten();
                Some((requests, receiver))
            },
            move |shell, (requests, receiver), _| {
                let moved_line = shell.handle_media_requests(requests);
                if let Some(receiver) = receiver {
                    shell.listen_media_requests(receiver);
                }
                if moved_line {
                    Change::Visible
                } else {
                    Change::Silent
                }
            },
        );
        match task {
            Ok(task) => {
                if let Some(media) = self.media.as_mut() {
                    media.requests = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not listen for media control requests"),
        }
    }

    fn handle_media_requests(&mut self, requests: Vec<MediaControlRequest>) -> bool {
        let mut moved_line = false;
        for request in requests {
            moved_line |= self.handle_media_request(request);
        }
        moved_line
    }

    fn apply_media_artwork(&mut self, server: &ServerId, cover: &CoverArtId, artwork: Artwork) {
        let background = self.background.clone();
        let Some(media) = self.media.as_mut() else {
            return;
        };
        let Some(source) = media.source.as_ref() else {
            return;
        };
        if &source.server != server {
            return;
        }
        let ready = matches!(artwork, Artwork::Stored(_));
        media.artwork.insert(cover.clone(), artwork);
        let still_playing = media
            .playing
            .as_ref()
            .is_some_and(|update| update.track.cover_art.as_ref() == Some(cover));
        if ready && still_playing {
            media.publish(&background);
        }
    }
}

fn drain(receiver: &Receiver<MediaControlRequest>) -> (Vec<MediaControlRequest>, bool) {
    let mut requests = Vec::new();
    let open = loop {
        match receiver.try_recv() {
            Ok(request) => requests.push(request),
            Err(TryRecvError::Empty) => break true,
            Err(TryRecvError::Disconnected) => break false,
        }
    };
    (requests, open)
}

pub(super) fn artwork_key(server: &ServerId, cover: &CoverArtId) -> CoverKey {
    CoverKey {
        server: server.clone(),
        cover: cover.clone(),
        side: ARTWORK_FETCH_SIZE,
    }
}

fn store_artwork(
    store: &CoverArtStore,
    server: &ServerId,
    library: &dyn MusicLibrary,
    cover: &CoverArtId,
) -> Artwork {
    let key = artwork_key(server, cover);
    let path = store.path_for(&key);
    let kept = store.freshness(&key).filter(|_| path.is_file());
    if kept == Some(Freshness::Checked) {
        return Artwork::Stored(path);
    }
    let bytes = match library.cover_art(cover, ARTWORK_FETCH_SIZE) {
        Ok(bytes) => bytes,
        Err(error) => {
            tracing::debug!(
                %error,
                cover_art_id = %cover,
                "artwork for the system media controls is unavailable"
            );
            return kept.map_or(Artwork::Unavailable, |_| Artwork::Stored(path));
        }
    };
    match store.store(&key, bytes.as_slice()) {
        Ok(stored) => stored.map_or(Artwork::Unavailable, Artwork::Stored),
        Err(error) => {
            tracing::warn!(
                %error,
                cover_art_id = %cover,
                "could not store artwork for the system media controls"
            );
            Artwork::Unavailable
        }
    }
}

#[cfg(test)]
mod tests;
