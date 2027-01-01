use std::collections::HashMap;
use std::hash::Hash;
use std::slice;
use std::sync::Arc;

use loom_domain::{
    AlbumCopy, ArtistCopy, ArtistDetail, ArtistId, ArtistInfo, Favorite, IdError, PlaylistId,
    Rating, ServerId, SongsCopy, Track, TrackId,
};
use rusqlite::Connection;

use super::lists::{self, ListKey, ListKind};
use super::songs::{self, SongsByKey};
use super::{LibraryScope, LibraryStore, ONLY_EDITION, albums, artists};
use crate::error::{CacheError, InvalidRow};

const SET_FAVORITE: &str = "UPDATE songs SET favorite = ?3 WHERE server_id = ?1 AND id = ?2";
const SET_RATING: &str = "UPDATE songs SET rating = ?3 WHERE server_id = ?1 AND id = ?2";

impl LibraryStore {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the songs cannot be read or a stored row is
    /// invalid.
    #[tracing::instrument(skip_all, fields(server_id = %scope.server))]
    pub fn load_songs(&mut self, scope: &LibraryScope) -> Result<SongsCopy, CacheError> {
        self.attempt(|connection| {
            let songs = songs::select(connection, &scope.server)?;
            let about = |kind| lists::subjects(connection, &scope.server, kind);
            let catalog = lists::find(connection, &ListKey::in_folder(scope, ListKind::Songs))?
                .map(|list| songs::entries(connection, list.id, &songs))
                .transpose()?;
            let albums = about(ListKind::Album)?
                .into_iter()
                .filter_map(|(list, _)| album(connection, list, &songs).transpose())
                .map(|album| album.map(|album| (album.album.id.clone(), album)))
                .collect::<Result<_, _>>()?;
            let playlists = about(ListKind::PlaylistSongs)?
                .into_iter()
                .map(|(list, playlist)| {
                    Ok((
                        read_id::<PlaylistId>(playlist)?,
                        songs::entries(connection, list, &songs)?,
                    ))
                })
                .collect::<Result<_, CacheError>>()?;
            let mut artists: HashMap<ArtistId, ArtistCopy> = HashMap::new();
            for (list, artist) in about(ListKind::Artist)? {
                known(&mut artists, artist)?.detail = artist_detail(connection, list)?;
            }
            for (list, artist) in about(ListKind::ArtistInfo)? {
                known(&mut artists, artist)?.info = Some(artists::select_info(connection, list)?);
            }
            for (list, artist) in about(ListKind::TopSongs)? {
                let top_songs = songs::entries(connection, list, &songs)?;
                known(&mut artists, artist)?.top_songs = Some(top_songs);
            }
            Ok(SongsCopy {
                catalog,
                albums,
                artists,
                playlists,
            })
        })
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the songs cannot be written.
    #[tracing::instrument(skip_all, fields(server_id = %scope.server, songs = songs.len()))]
    pub fn save_songs(
        &mut self,
        scope: &LibraryScope,
        songs: &[Arc<Track>],
    ) -> Result<(), CacheError> {
        let key = ListKey::in_folder(scope, ListKind::Songs);
        self.save(&key, ONLY_EDITION, songs, songs::insert)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the album cannot be written.
    #[tracing::instrument(skip_all, fields(server_id = %server, album_id = %shown.album.id))]
    pub fn save_album(&mut self, server: &ServerId, shown: &AlbumCopy) -> Result<(), CacheError> {
        let key = ListKey::album(server, &shown.album.id);
        self.save(&key, ONLY_EDITION, slice::from_ref(shown), insert_album)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the songs cannot be written.
    #[tracing::instrument(skip_all, fields(server_id = %server, playlist_id = %playlist))]
    pub fn save_playlist_songs(
        &mut self,
        server: &ServerId,
        playlist: &PlaylistId,
        songs: &[Arc<Track>],
    ) -> Result<(), CacheError> {
        let key = ListKey::playlist(server, playlist);
        self.save(&key, ONLY_EDITION, songs, songs::insert)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the artist cannot be written.
    #[tracing::instrument(skip_all, fields(server_id = %server, artist_id = %detail.artist.id))]
    pub fn save_artist(
        &mut self,
        server: &ServerId,
        detail: &ArtistDetail,
    ) -> Result<(), CacheError> {
        let key = ListKey::artist(server, ListKind::Artist, &detail.artist.id);
        self.save(&key, ONLY_EDITION, slice::from_ref(detail), insert_artist)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when what is told of the artist cannot be
    /// written.
    #[tracing::instrument(skip_all, fields(server_id = %server, artist_id = %artist))]
    pub fn save_artist_info(
        &mut self,
        server: &ServerId,
        artist: &ArtistId,
        info: &ArtistInfo,
    ) -> Result<(), CacheError> {
        let key = ListKey::artist(server, ListKind::ArtistInfo, artist);
        let info = slice::from_ref(info);
        self.save(&key, ONLY_EDITION, info, artists::insert_info)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the songs cannot be written.
    #[tracing::instrument(skip_all, fields(server_id = %server, artist_id = %artist))]
    pub fn save_top_songs(
        &mut self,
        server: &ServerId,
        artist: &ArtistId,
        songs: &[Arc<Track>],
    ) -> Result<(), CacheError> {
        let key = ListKey::artist(server, ListKind::TopSongs, artist);
        self.save(&key, ONLY_EDITION, songs, songs::insert)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the favorite cannot be written.
    pub fn set_track_favorite(
        &mut self,
        server: &ServerId,
        track: &TrackId,
        favorite: Favorite,
    ) -> Result<(), CacheError> {
        let starred = favorite == Favorite::Starred;
        self.change(server, SET_FAVORITE, track.as_ref(), starred)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the rating cannot be written.
    pub fn set_track_rating(
        &mut self,
        server: &ServerId,
        track: &TrackId,
        rating: Rating,
    ) -> Result<(), CacheError> {
        self.change(server, SET_RATING, track.as_ref(), u8::from(rating))
    }
}

fn read_id<Id>(text: String) -> Result<Id, InvalidRow>
where
    Id: TryFrom<String, Error = IdError>,
{
    Ok(Id::try_from(text)?)
}

fn known<Id, Known>(
    everything: &mut HashMap<Id, Known>,
    subject: String,
) -> Result<&mut Known, InvalidRow>
where
    Id: TryFrom<String, Error = IdError> + Eq + Hash,
    Known: Default,
{
    Ok(everything.entry(read_id(subject)?).or_default())
}

fn insert_album(connection: &Connection, list: i64, shown: &[AlbumCopy]) -> Result<(), CacheError> {
    for AlbumCopy { album, tracks } in shown {
        albums::insert(connection, list, slice::from_ref(album))?;
        songs::insert(connection, list, tracks)?;
    }
    Ok(())
}

fn album(
    connection: &Connection,
    list: i64,
    songs: &SongsByKey,
) -> Result<Option<AlbumCopy>, CacheError> {
    let Some(album) = albums::select(connection, list)?.into_iter().next() else {
        return Ok(None);
    };
    Ok(Some(AlbumCopy {
        album,
        tracks: songs::entries(connection, list, songs)?,
    }))
}

fn insert_artist(
    connection: &Connection,
    list: i64,
    shown: &[ArtistDetail],
) -> Result<(), CacheError> {
    for ArtistDetail { artist, albums } in shown {
        artists::insert(connection, list, slice::from_ref(artist))?;
        albums::insert(connection, list, albums)?;
    }
    Ok(())
}

fn artist_detail(connection: &Connection, list: i64) -> Result<Option<ArtistDetail>, CacheError> {
    let Some(artist) = artists::select(connection, list)?.into_iter().next() else {
        return Ok(None);
    };
    Ok(Some(ArtistDetail {
        artist,
        albums: albums::select(connection, list)?,
    }))
}

#[cfg(test)]
mod tests;
