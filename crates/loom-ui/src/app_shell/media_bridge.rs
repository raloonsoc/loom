use std::collections::HashMap;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use gpui_kit::{AppContext, Context, EventEmitter, Task};
use loom_cache::CoverArtStore;
use loom_domain::{CoverArtId, MediaControlRequest, NowPlaying, PlaybackState, ServerId, Track};

use super::player_bar::drain;
use crate::music_library::MusicLibrary;
use crate::system_media::{MediaSessionPort, SystemMedia};

pub(super) const MEDIA_POLL_INTERVAL: Duration = Duration::from_millis(50);
const ARTWORK_FETCH_SIZE: NonZeroU32 = NonZeroU32::new(600).unwrap();

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MediaUpdate {
    pub(super) track: Track,
    pub(super) state: PlaybackState,
    pub(super) position: Duration,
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
    _requests: Task<()>,
}

impl EventEmitter<MediaControlRequest> for MediaBridge {}

impl MediaBridge {
    pub(super) fn new(media: SystemMedia, cx: &Context<Self>) -> Self {
        let SystemMedia {
            session,
            requests,
            artwork,
        } = media;
        Self {
            session,
            store: artwork,
            source: None,
            artwork: HashMap::new(),
            playing: None,
            _requests: Self::listen(requests, cx),
        }
    }

    pub(super) fn connect(&mut self, server: ServerId, library: Arc<dyn MusicLibrary>) {
        self.source = Some(ArtworkSource { server, library });
        self.artwork.clear();
        self.playing = None;
        self.session.clear();
    }

    pub(super) fn show(&mut self, update: Option<MediaUpdate>, cx: &mut Context<Self>) {
        self.playing = update;
        self.publish(cx);
    }

    fn listen(requests: Receiver<MediaControlRequest>, cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |bridge, cx| {
            loop {
                cx.background_executor().timer(MEDIA_POLL_INTERVAL).await;
                let (received, open) = drain(&requests);
                if received.is_empty() && open {
                    continue;
                }
                let delivered = bridge.update(cx, |_, cx| {
                    for request in received {
                        cx.emit(request);
                    }
                });
                if delivered.is_err() || !open {
                    return;
                }
            }
        })
    }

    fn publish(&mut self, cx: &mut Context<Self>) {
        let Some(update) = self.playing.clone() else {
            self.session.clear();
            return;
        };
        let artwork = update
            .track
            .cover_art
            .as_ref()
            .and_then(|cover| self.artwork_path(cover, cx));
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

    fn artwork_path(&mut self, cover: &CoverArtId, cx: &mut Context<Self>) -> Option<PathBuf> {
        match self.artwork.get(cover) {
            Some(Artwork::Stored(path)) => return Some(path.clone()),
            Some(Artwork::Fetching | Artwork::Unavailable) => return None,
            None => {}
        }
        let source = self.source.as_ref()?;
        self.artwork.insert(cover.clone(), Artwork::Fetching);
        let (store, server, library, cover) = (
            Arc::clone(&self.store),
            source.server.clone(),
            Arc::clone(&source.library),
            cover.clone(),
        );
        cx.spawn(async move |bridge, cx| {
            let fetched = cover.clone();
            let artwork = cx
                .background_spawn(async move {
                    store_artwork(&store, &server, library.as_ref(), &fetched)
                })
                .await;
            let stored = bridge.update(cx, |bridge, cx| {
                let ready = matches!(artwork, Artwork::Stored(_));
                bridge.artwork.insert(cover.clone(), artwork);
                let still_playing = bridge
                    .playing
                    .as_ref()
                    .is_some_and(|update| update.track.cover_art.as_ref() == Some(&cover));
                if ready && still_playing {
                    bridge.publish(cx);
                }
            });
            if stored.is_err() {
                tracing::debug!("the media bridge closed before the artwork was stored");
            }
        })
        .detach();
        None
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
            tracing::debug!(%error, cover_art_id = %cover, "artwork for the system media controls is unavailable");
            return Artwork::Unavailable;
        }
    };
    match store.store(server, cover, bytes.as_slice()) {
        Ok(path) => Artwork::Stored(path),
        Err(error) => {
            tracing::warn!(%error, cover_art_id = %cover, "could not store artwork for the system media controls");
            Artwork::Unavailable
        }
    }
}
