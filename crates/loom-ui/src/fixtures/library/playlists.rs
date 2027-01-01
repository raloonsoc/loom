use super::{
    ARTIST_ID_PREFIX, FakeLibrary, LONG_PLAYLIST_TRACKS, PLAYLIST_OWNER, SHORT_PLAYLIST_TRACKS,
    TRACK_SECONDS,
};
use loom_domain::{
    AlbumId, ArtistCredits, ArtistId, CoverArtId, CreditedArtist, Favorite, Playlist,
    PlaylistDetail, PlaylistId, PlaylistVisibility, Rating, ReplayGain, Track, TrackFormat,
    TrackId, TrackOrigin,
};
use loom_subsonic::{ErrorCode, PlaylistChanges, SubsonicError};
use std::sync::PoisonError;
use std::sync::atomic::Ordering;
use std::time::Duration;

impl FakeLibrary {
    pub(super) fn initial_playlists() -> Result<Vec<PlaylistDetail>, SubsonicError> {
        [LONG_PLAYLIST_TRACKS, SHORT_PLAYLIST_TRACKS]
            .into_iter()
            .enumerate()
            .map(|(index, count)| {
                let tracks = (0..count)
                    .map(|number| Self::playlist_track(index, number))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(PlaylistDetail {
                    playlist: Self::playlist_header(
                        PlaylistId::try_from(format!("playlist-{index}"))?,
                        format!("Playlist {index}"),
                        &tracks,
                    ),
                    tracks,
                })
            })
            .collect()
    }

    /// # Errors
    ///
    /// Returns an error if a fixture track, album, or artist ID is invalid.
    pub fn playlist_track(playlist: usize, number: usize) -> Result<Track, SubsonicError> {
        Ok(Track {
            id: TrackId::try_from(format!("playlist-{playlist}-track-{number}"))?,
            title: format!("Song {number}"),
            album: Some(format!("Album {number}")),
            album_id: Some(AlbumId::try_from(format!("album-{number}"))?),
            artists: ArtistCredits::from(CreditedArtist {
                id: Some(ArtistId::try_from(format!("{ARTIST_ID_PREFIX}{number}"))?),
                name: format!("Artist {number}"),
            }),
            album_artists: ArtistCredits::default(),
            contributors: Vec::new(),
            track_number: None,
            disc_number: None,
            year: None,
            genre: None,
            duration: Some(Duration::from_secs(TRACK_SECONDS)),
            cover_art: None,
            rating: Rating::Unrated,
            favorite: Favorite::Unstarred,
            replay_gain: ReplayGain::default(),
            format: TrackFormat::default(),
            last_played: None,
            origin: TrackOrigin::Library,
        })
    }

    pub fn with_playlist_covers(self) -> Self {
        {
            let mut playlists = self
                .playlists
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            for (index, detail) in playlists.iter_mut().enumerate() {
                assign_track_covers(detail, index);
                if let Ok(id) = CoverArtId::try_from(format!("playlist-{index}-cover")) {
                    detail.playlist.cover_art = Some(id);
                }
            }
        }
        self
    }

    pub fn with_playlist_mosaic(self) -> Self {
        {
            let mut playlists = self
                .playlists
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            for (index, detail) in playlists.iter_mut().enumerate() {
                assign_track_covers(detail, index);
            }
        }
        self
    }

    pub(super) fn playlist_header(id: PlaylistId, name: String, tracks: &[Track]) -> Playlist {
        Playlist {
            id,
            name,
            owner: Some(PLAYLIST_OWNER.to_owned()),
            comment: None,
            track_count: u32::try_from(tracks.len()).unwrap_or(u32::MAX),
            duration: tracks.iter().filter_map(|track| track.duration).sum(),
            cover_art: None,
            visibility: PlaylistVisibility::Private,
        }
    }

    pub(super) fn track_by_id(id: &TrackId) -> Result<Track, SubsonicError> {
        let (album, number) = id
            .as_ref()
            .rsplit_once("-track-")
            .ok_or(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            })?;
        let number: usize = number.parse().unwrap_or_default();
        Self::tracks(&AlbumId::try_from(album)?)?
            .into_iter()
            .nth(number)
            .map(|track| Track {
                id: id.clone(),
                ..track
            })
            .ok_or(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            })
    }

    pub(super) fn edit_playlist(
        &self,
        id: &PlaylistId,
        edit: impl FnOnce(&mut PlaylistDetail) -> Result<(), SubsonicError>,
    ) -> Result<(), SubsonicError> {
        self.accept_playlist_edit()?;
        let mut playlists = self
            .playlists
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let detail = playlists
            .iter_mut()
            .find(|detail| detail.playlist.id == *id)
            .ok_or(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            })?;
        edit(detail)?;
        detail.playlist = Self::playlist_header(
            detail.playlist.id.clone(),
            detail.playlist.name.clone(),
            &detail.tracks,
        );
        Ok(())
    }

    pub(super) fn fixture_create_playlist(
        &self,
        name: &str,
        tracks: &[TrackId],
    ) -> Result<Option<PlaylistDetail>, SubsonicError> {
        let mut playlists = self
            .playlists
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let id = PlaylistId::try_from(format!("playlist-{}", playlists.len()))?;
        let tracks = tracks
            .iter()
            .map(Self::track_by_id)
            .collect::<Result<Vec<_>, _>>()?;
        let detail = PlaylistDetail {
            playlist: Self::playlist_header(id, name.to_owned(), &tracks),
            tracks,
        };
        playlists.push(detail.clone());
        Ok(Some(detail))
    }

    pub(super) fn fixture_update_playlist(
        &self,
        id: &PlaylistId,
        changes: &PlaylistChanges,
    ) -> Result<(), SubsonicError> {
        self.edit_playlist(id, |detail| {
            for index in changes.removal_order() {
                if index < detail.tracks.len() {
                    detail.tracks.remove(index);
                }
            }
            for track in &changes.added {
                detail.tracks.push(Self::track_by_id(track)?);
            }
            Ok(())
        })
    }

    pub(super) fn fixture_replace_playlist_tracks(
        &self,
        id: &PlaylistId,
        tracks: &[TrackId],
    ) -> Result<(), SubsonicError> {
        self.edit_playlist(id, |detail| {
            let replaced = tracks
                .iter()
                .map(|track| {
                    detail
                        .tracks
                        .iter()
                        .find(|existing| existing.id == *track)
                        .cloned()
                        .map_or_else(|| Self::track_by_id(track), Ok)
                })
                .collect::<Result<Vec<_>, _>>()?;
            detail.tracks = replaced;
            Ok(())
        })
    }

    fn accept_playlist_edit(&self) -> Result<(), SubsonicError> {
        if self.rejecting_playlist_edits.load(Ordering::SeqCst) {
            return Err(SubsonicError::Server {
                code: ErrorCode::Generic,
                message: None,
            });
        }
        Ok(())
    }

    pub(super) fn fixture_delete_playlist(&self, id: &PlaylistId) -> Result<(), SubsonicError> {
        self.accept_playlist_edit()?;
        self.playlists
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|detail| detail.playlist.id != *id);
        Ok(())
    }

    pub(super) fn fixture_playlist(
        &self,
        id: &PlaylistId,
    ) -> Result<PlaylistDetail, SubsonicError> {
        self.stored_playlists()
            .into_iter()
            .find(|detail| detail.playlist.id == *id)
            .ok_or(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            })
    }
}

fn assign_track_covers(detail: &mut PlaylistDetail, playlist: usize) {
    for (position, track) in detail.tracks.iter_mut().enumerate() {
        if let Ok(id) = CoverArtId::try_from(format!("playlist-{playlist}-track-cover-{position}"))
        {
            track.cover_art = Some(id);
        }
    }
}
