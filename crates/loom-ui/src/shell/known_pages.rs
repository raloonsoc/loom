mod catalog;
mod open;
mod source;

use std::collections::HashMap;
use std::sync::Arc;

use loom_domain::{
    Album, AlbumCopy, AlbumId, Artist, ArtistCopy, ArtistDetail, ArtistId, ArtistInfo, CoverArtId,
    Favorite, MusicFolderId, PlaylistDetail, PlaylistId, PlaylistSort, SongsCopy, Track,
};
use loom_subsonic::StarTarget;

use super::artist_page::ArtistPage;
use super::library::Browser;
use super::playlist_page::sort;
use super::sidebar::LibraryView;
use crate::{KeptLibrary, PlaylistSorts};

pub(super) use catalog::Catalog;
pub(super) use source::PlaylistSource;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct KnownPlaylist {
    pub(super) songs: Vec<Arc<Track>>,
    pub(super) order: PlaylistSort,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct KnownAlbum {
    pub(super) album: Album,
    pub(super) tracks: Option<Vec<Track>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct KnownArtist {
    pub(super) detail: ArtistDetail,
    pub(super) info: Option<ArtistInfo>,
    pub(super) top_songs: KnownSongs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum KnownSongs {
    Here(Vec<Track>),
    Expected,
    Unknown,
}

#[derive(Default)]
pub(super) struct KnownPages {
    catalog: Option<Arc<Catalog>>,
    albums: HashMap<AlbumId, AlbumCopy>,
    artists: HashMap<ArtistId, ArtistCopy>,
    playlists: HashMap<PlaylistId, KnownPlaylist>,
}

pub(super) fn shared(tracks: &[Track]) -> Vec<Arc<Track>> {
    tracks.iter().cloned().map(Arc::new).collect()
}

fn owned(tracks: &[Arc<Track>]) -> Vec<Track> {
    tracks.iter().map(|track| Track::clone(track)).collect()
}

impl KnownPages {
    fn read(kept: &KeptLibrary, folder: Option<MusicFolderId>, sorts: &dyn PlaylistSorts) -> Self {
        let SongsCopy {
            catalog,
            albums,
            artists,
            playlists,
        } = kept.load_songs(folder);
        Self {
            catalog: catalog.map(Catalog::new).map(Arc::new),
            albums,
            artists,
            playlists: playlists
                .into_iter()
                .map(|(playlist, songs)| {
                    let order = sort::saved(sorts, &playlist);
                    (playlist, KnownPlaylist { songs, order })
                })
                .collect(),
        }
    }

    fn add_older(&mut self, older: Self) {
        self.catalog = self.catalog.take().or(older.catalog);
        for (album, known) in older.albums {
            self.albums.entry(album).or_insert(known);
        }
        for (playlist, known) in older.playlists {
            self.playlists.entry(playlist).or_insert(known);
        }
        for (artist, known) in older.artists {
            let current = self.artists.entry(artist).or_default();
            current.detail = current.detail.take().or(known.detail);
            current.info = current.info.take().or(known.info);
            current.top_songs = current.top_songs.take().or(known.top_songs);
        }
    }

    pub(super) fn catalog(&self) -> Option<&Arc<Catalog>> {
        self.catalog.as_ref()
    }

    pub(super) fn keep_catalog(&mut self, catalog: Arc<Catalog>) {
        self.catalog = Some(catalog);
    }

    pub(super) fn keep_album(&mut self, shown: AlbumCopy) {
        self.albums.insert(shown.album.id.clone(), shown);
    }

    pub(super) fn keep_artist(&mut self, detail: ArtistDetail) {
        let artist = detail.artist.id.clone();
        self.artists.entry(artist).or_default().detail = Some(detail);
    }

    pub(super) fn keep_artist_info(&mut self, artist: ArtistId, info: ArtistInfo) {
        self.artists.entry(artist).or_default().info = Some(info);
    }

    pub(super) fn keep_top_songs(&mut self, artist: ArtistId, songs: Vec<Arc<Track>>) {
        self.artists.entry(artist).or_default().top_songs = Some(songs);
    }

    pub(super) fn keep_playlist(&mut self, playlist: PlaylistId, known: KnownPlaylist) {
        self.playlists.insert(playlist, known);
    }

    pub(super) fn keep_order(&mut self, playlist: &PlaylistId, order: PlaylistSort) {
        if let Some(known) = self.playlists.get_mut(playlist) {
            known.order = order;
        }
    }

    pub(super) fn keep_favorite(&mut self, target: &StarTarget, favorite: Favorite) {
        match target {
            StarTarget::Album(album) => {
                if let Some(known) = self.albums.get_mut(album) {
                    known.album.favorite = favorite;
                }
            }
            StarTarget::Artist(artist) => {
                if let Some(detail) = self
                    .artists
                    .get_mut(artist)
                    .and_then(|known| known.detail.as_mut())
                {
                    detail.artist.favorite = favorite;
                }
            }
            StarTarget::Track(_) => {}
        }
    }

    pub(super) fn retain_playlists(&mut self, exists: impl Fn(&PlaylistId) -> bool) {
        self.playlists.retain(|playlist, _| exists(playlist));
    }

    fn album(&self, id: &AlbumId, listed: Option<&Album>) -> Option<KnownAlbum> {
        let opened = self.albums.get(id);
        let count = listed.and_then(|album| album.track_count);
        let has_every_song = |known: &&AlbumCopy| {
            count.is_none_or(|count| u32::try_from(known.tracks.len()) == Ok(count))
        };
        if let Some(known) = opened.filter(has_every_song) {
            return Some(known.into());
        }
        let songs = self
            .catalog
            .as_ref()
            .zip(count)
            .and_then(|(catalog, count)| catalog.whole_album(id, count));
        match (listed, songs, opened) {
            (Some(album), Some(songs), _) => Some(KnownAlbum {
                album: album.clone(),
                tracks: Some(owned(songs)),
            }),
            (_, _, Some(known)) => Some(known.into()),
            (Some(album), None, None) => Some(KnownAlbum {
                album: album.clone(),
                tracks: None,
            }),
            (None, _, None) => None,
        }
    }

    fn gives_top_songs(&self) -> bool {
        self.artists.values().any(|known| {
            known
                .top_songs
                .as_ref()
                .is_some_and(|songs| !songs.is_empty())
        })
    }

    fn artist<'a>(
        &self,
        id: &ArtistId,
        listed: Option<&Artist>,
        albums: impl Iterator<Item = &'a Album>,
    ) -> Option<KnownArtist> {
        let opened = self.artists.get(id);
        let detail = match opened.and_then(|known| known.detail.as_ref()) {
            Some(detail) => detail.clone(),
            None => ArtistDetail {
                artist: listed?.clone(),
                albums: albums
                    .filter(|album| {
                        let credited = &album.artists.artists;
                        credited.iter().any(|artist| artist.id.as_ref() == Some(id))
                    })
                    .cloned()
                    .collect(),
            },
        };
        let top_songs = match opened.and_then(|known| known.top_songs.as_ref()) {
            Some(songs) => KnownSongs::Here(owned(songs)),
            None if self.gives_top_songs() => KnownSongs::Expected,
            None => KnownSongs::Unknown,
        };
        Some(KnownArtist {
            detail: detail.newest_first(),
            info: opened.and_then(|known| known.info.clone()),
            top_songs,
        })
    }
}

impl From<&AlbumCopy> for KnownAlbum {
    fn from(known: &AlbumCopy) -> Self {
        Self {
            album: known.album.clone(),
            tracks: Some(owned(&known.tracks)),
        }
    }
}

impl Browser {
    fn listed_albums(&self) -> impl Iterator<Item = &Album> {
        self.view_page(LibraryView::Albums)
            .and_then(|page| page.albums.as_ref())
            .into_iter()
            .chain(self.filtered.as_ref().map(|page| &page.albums))
            .flat_map(|list| &list.albums)
            .chain(self.artist.iter().flat_map(ArtistPage::albums))
            .chain(self.home.albums())
    }

    pub(super) fn known_album(&self, id: &AlbumId) -> Option<KnownAlbum> {
        let listed = self.listed_albums().find(|album| album.id == *id);
        self.known.album(id, listed)
    }

    pub(super) fn known_artist(&self, id: &ArtistId) -> Option<KnownArtist> {
        let albums = self
            .view_page(LibraryView::Albums)
            .and_then(|page| page.albums.as_ref())
            .into_iter()
            .flat_map(|list| &list.albums);
        self.known.artist(id, self.artists.find(id), albums)
    }

    pub(super) fn known_photo(&self, artist: &ArtistId) -> Option<&CoverArtId> {
        let listed = self.artists.find(artist);
        listed
            .or_else(|| Some(&self.known.artists.get(artist)?.detail.as_ref()?.artist))?
            .cover_art
            .as_ref()
    }

    pub(super) fn known_playlist(&self, id: &PlaylistId) -> Option<(PlaylistDetail, PlaylistSort)> {
        let known = self.known.playlists.get(id)?;
        let playlist = self
            .playlists
            .entries
            .iter()
            .find(|playlist| playlist.id == *id)?;
        let detail = PlaylistDetail {
            playlist: playlist.clone(),
            tracks: owned(&known.songs),
        };
        Some((detail, known.order))
    }
}
