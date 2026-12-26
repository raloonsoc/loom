use std::collections::HashMap;
use std::num::NonZeroU32;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use loom_cache::CoverArtStore;
use loom_domain::{CoverArtId, MediaControlRequest, NowPlaying, PlaybackState, ServerId, Track};
use loom_os::{MediaSession, request_channel};
use rune::WindowHandle;

use super::Shell;
use super::screen::{LibraryContent, Screen};
use crate::background::{Background, Change, Task, Tick};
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
    requests: Receiver<MediaControlRequest>,
    _requests: Option<Task>,
}

impl MediaBridge {
    pub(super) fn new(media: SystemMedia, background: &Background<Shell>) -> Self {
        let SystemMedia {
            session,
            requests,
            artwork,
        } = media;
        let scheduled = background.every(
            MEDIA_REQUESTS_TASK,
            MEDIA_POLL_INTERVAL,
            |shell: &mut Shell, _| shell.poll_media_requests(),
        );
        let requests_task = match scheduled {
            Ok(task) => Some(task),
            Err(error) => {
                tracing::warn!(%error, "could not listen for media control requests");
                None
            }
        };
        Self {
            session,
            store: artwork,
            source: None,
            artwork: HashMap::new(),
            playing: None,
            requests,
            _requests: requests_task,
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
        let library = Arc::clone(&source.library);
        let stored_cover = cover.clone();
        let fetched = cover.clone();
        let scheduled = background.run(
            MEDIA_ARTWORK_TASK,
            move || store_artwork(&store, &server, library.as_ref(), &fetched),
            move |shell, artwork, _| {
                shell.apply_media_artwork(&stored_cover, artwork);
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
    pub(super) fn attach_window(&mut self, window: WindowHandle) {
        self.window = Some(window);
        self.start_system_media();
    }

    fn start_system_media(&mut self) {
        let Some(artwork) = self.artwork.clone() else {
            return;
        };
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
        let media = SystemMedia {
            session: Box::new(session),
            requests,
            artwork,
        };
        self.media = Some(MediaBridge::new(media, &self.background));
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

    fn poll_media_requests(&mut self) -> Tick {
        let (received, open) = match self.media.as_ref() {
            Some(media) => drain(&media.requests),
            None => return ControlFlow::Break(Change::Silent),
        };
        for request in received {
            self.handle_media_request(request);
        }
        if open {
            ControlFlow::Continue(Change::Silent)
        } else {
            ControlFlow::Break(Change::Silent)
        }
    }

    fn apply_media_artwork(&mut self, cover: &CoverArtId, artwork: Artwork) {
        let background = self.background.clone();
        let Some(media) = self.media.as_mut() else {
            return;
        };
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

fn drain(requests: &Receiver<MediaControlRequest>) -> (Vec<MediaControlRequest>, bool) {
    let mut received = Vec::new();
    loop {
        match requests.try_recv() {
            Ok(request) => received.push(request),
            Err(TryRecvError::Empty) => return (received, true),
            Err(TryRecvError::Disconnected) => return (received, false),
        }
    }
}

fn store_artwork(
    store: &CoverArtStore,
    server: &ServerId,
    library: &dyn MusicLibrary,
    cover: &CoverArtId,
) -> Artwork {
    let path = store.path_for(server, cover);
    if path.is_file() {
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
            return Artwork::Unavailable;
        }
    };
    match store.store(server, cover, bytes.as_slice()) {
        Ok(path) => Artwork::Stored(path),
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
