use super::{
    ALBUM_GENRES, ALBUM_YEAR_SPAN, ARTIST_ID_PREFIX, AlbumKind, DUET_PARTNER, DUET_PARTNER_ID,
    FEATURED_ARTIST, FEATURING_TRACK, FIRST_ALBUM_YEAR, FIRST_DISC_TRACKS, FakeLibrary,
    FavoriteReplies, LONG_TRACK_TITLE, MIX_ARTIST_PREFIX, MIX_SONGS, MIX_TRACK_PREFIX,
    REISSUE_DISC_TITLES, REISSUE_LABEL, REISSUE_ORIGINAL_YEAR, STARRED_ALBUM, STARRED_TRACK,
    SongLists, TRACK_COVER_PREFIX, TRACK_SECONDS, TRACKS_PER_ALBUM, TrackTitles,
};
use loom_domain::{
    Album, AlbumDetail, AlbumId, AlbumMetadata, Artist, ArtistCredits, ArtistId, CoverArtId,
    CreditedArtist, DiscTitle, ExplicitStatus, Favorite, LibraryItems, Rating, ReleaseDate,
    ReleaseType, ReplayGain, SearchQuery, Track, TrackFormat, TrackId, TrackOrigin,
};
use loom_subsonic::{AlbumListType, RequestError, StarTarget, SubsonicError};
use std::sync::PoisonError;
use std::sync::atomic::Ordering;
use std::time::Duration;

const MOST_LISTED_SONGS: usize = 20_000;

impl FakeLibrary {
    pub fn with_listed_songs(mut self) -> Self {
        self.songs_listed = SongLists::EveryAlbum;
        self.song_catalog = (0..self.album_count())
            .filter_map(|index| Self::album(index).ok())
            .filter_map(|album| Self::first_tracks(&album.id, self.tracks_per_album).ok())
            .flatten()
            .take(MOST_LISTED_SONGS)
            .collect();
        self
    }

    pub(super) fn counted(&self, album: Album) -> Album {
        Album {
            track_count: match self.songs_listed {
                SongLists::EveryAlbum => u32::try_from(self.tracks_per_album).ok(),
                SongLists::Chosen => album.track_count,
            },
            ..album
        }
    }

    pub(super) fn mix(&self) -> Result<Vec<Track>, SubsonicError> {
        if !self.last_fm {
            return Ok(Vec::new());
        }
        (0..MIX_SONGS)
            .map(|number| {
                Ok(Track {
                    id: TrackId::try_from(format!("{MIX_TRACK_PREFIX}{number}"))?,
                    artists: ArtistCredits::from(CreditedArtist {
                        id: None,
                        name: format!("{MIX_ARTIST_PREFIX}{number}"),
                    }),
                    ..Self::playlist_track(0, number)?
                })
            })
            .collect()
    }

    #[must_use]
    pub fn album_genre(index: usize) -> &'static str {
        ALBUM_GENRES[index % ALBUM_GENRES.len()]
    }

    #[must_use]
    pub fn album_year(index: usize) -> u16 {
        FIRST_ALBUM_YEAR + u16::try_from(index % ALBUM_YEAR_SPAN).unwrap_or_default()
    }

    pub(super) fn lists(index: usize, list: &AlbumListType) -> bool {
        match list {
            AlbumListType::ByGenre(genre) => Self::album_genre(index) == genre,
            AlbumListType::ByYear(years) => {
                (years.from()..=years.to()).contains(&Self::album_year(index))
            }
            _ => true,
        }
    }

    pub fn album_requests(&self) -> Vec<AlbumListType> {
        self.album_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn search_requests(&self) -> Vec<SearchQuery> {
        self.search_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// # Errors
    ///
    /// Returns an error if a fixture ID is invalid.
    pub fn search_results() -> Result<LibraryItems, SubsonicError> {
        let album = Self::album(0)?;
        Ok(LibraryItems {
            artists: vec![Self::artist_named(0)?],
            tracks: Self::tracks(&album.id)?,
            albums: vec![album],
        })
    }

    pub fn star_on_server(&self, target: StarTarget) {
        self.favorite_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((target, Favorite::Starred));
    }

    pub(super) fn is_starred(&self, target: &StarTarget, initially: Favorite) -> bool {
        if self.favorite_replies == FavoriteReplies::Reject {
            return initially == Favorite::Starred;
        }
        self.favorite_changes()
            .iter()
            .rev()
            .find(|(changed, _)| changed == target)
            .map_or(initially, |(_, favorite)| *favorite)
            == Favorite::Starred
    }

    pub(super) fn starred_items(&self) -> Result<LibraryItems, SubsonicError> {
        let albums = (0..self.album_count())
            .map(Self::album)
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|album| self.is_starred(&StarTarget::Album(album.id.clone()), album.favorite))
            .map(|album| Album {
                favorite: Favorite::Starred,
                ..album
            })
            .collect();
        let first_album = Self::album(0)?;
        let tracks = Self::tracks(&first_album.id)?
            .into_iter()
            .filter(|track| self.is_starred(&StarTarget::Track(track.id.clone()), track.favorite))
            .collect();
        Ok(LibraryItems {
            artists: Vec::new(),
            albums,
            tracks,
        })
    }

    pub(crate) fn artist_named(index: usize) -> Result<Artist, SubsonicError> {
        Ok(Artist {
            id: ArtistId::try_from(format!("{ARTIST_ID_PREFIX}{index}"))?,
            name: format!("Artist {index}"),
            album_count: Some(1),
            cover_art: None,
            favorite: Favorite::Unstarred,
        })
    }

    pub(super) fn duet(album: Album) -> Result<Album, SubsonicError> {
        let mut artists = album.artists.artists;
        let lead = artists
            .first()
            .map_or_else(String::new, |artist| artist.name.clone());
        artists.push(CreditedArtist {
            id: Some(ArtistId::try_from(DUET_PARTNER_ID)?),
            name: DUET_PARTNER.to_owned(),
        });
        Ok(Album {
            artists: ArtistCredits::new(Some(format!("{lead} & {DUET_PARTNER}")), artists),
            ..album
        })
    }

    pub(super) fn reissue(album: Album) -> Album {
        Album {
            metadata: AlbumMetadata {
                disc_titles: REISSUE_DISC_TITLES
                    .iter()
                    .zip(1..)
                    .map(|(title, disc)| DiscTitle {
                        disc,
                        title: (*title).to_owned(),
                    })
                    .collect(),
                release_types: vec![ReleaseType::Album, ReleaseType::Compilation],
                original_release_date: Some(ReleaseDate::Year(REISSUE_ORIGINAL_YEAR)),
                record_labels: vec![REISSUE_LABEL.to_owned()],
                explicit_status: ExplicitStatus::Explicit,
                ..AlbumMetadata::default()
            },
            ..album
        }
    }

    pub(super) fn reissue_disc(track_number: Option<u32>) -> u32 {
        if track_number.unwrap_or_default() <= FIRST_DISC_TRACKS {
            1
        } else {
            2
        }
    }

    /// # Errors
    ///
    /// Returns an error if the composed cover ID is invalid.
    pub fn track_cover(track: &TrackId) -> Result<CoverArtId, SubsonicError> {
        Ok(CoverArtId::try_from(format!(
            "{TRACK_COVER_PREFIX}{track}"
        ))?)
    }

    /// # Errors
    ///
    /// Returns an error if a fixture track ID is invalid.
    pub fn tracks(album: &AlbumId) -> Result<Vec<Track>, SubsonicError> {
        Self::first_tracks(album, TRACKS_PER_ALBUM)
    }

    fn first_tracks(album: &AlbumId, count: usize) -> Result<Vec<Track>, SubsonicError> {
        (0..count)
            .map(|number| {
                Ok(Track {
                    id: TrackId::try_from(format!("{album}-track-{number}"))?,
                    title: if number == FEATURING_TRACK {
                        format!("Track {number} (Feat. {FEATURED_ARTIST})")
                    } else {
                        format!("Track {number}")
                    },
                    album: None,
                    album_id: Some(album.clone()),
                    artists: ArtistCredits::default(),
                    album_artists: ArtistCredits::default(),
                    contributors: Vec::new(),
                    track_number: u32::try_from(number + 1).ok(),
                    disc_number: None,
                    year: None,
                    genre: None,
                    duration: Some(Duration::from_secs(TRACK_SECONDS)),
                    cover_art: None,
                    rating: Rating::Unrated,
                    favorite: if number == STARRED_TRACK {
                        Favorite::Starred
                    } else {
                        Favorite::Unstarred
                    },
                    replay_gain: ReplayGain::default(),
                    format: TrackFormat::default(),
                    last_played: None,
                    origin: TrackOrigin::Library,
                })
            })
            .collect()
    }

    pub(super) fn album(index: usize) -> Result<Album, SubsonicError> {
        Ok(Album {
            id: AlbumId::try_from(format!("album-{index}"))?,
            name: format!("Album {index:05}"),
            artists: ArtistCredits::from(CreditedArtist {
                id: Some(ArtistId::try_from(format!("{ARTIST_ID_PREFIX}{index}"))?),
                name: format!("Artist {index}"),
            }),
            year: Some(Self::album_year(index)),
            genres: vec![Self::album_genre(index).to_owned()],
            track_count: None,
            duration: None,
            cover_art: Some(CoverArtId::try_from(format!("cover-{index}"))?),
            rating: Rating::Unrated,
            favorite: if index == STARRED_ALBUM {
                Favorite::Starred
            } else {
                Favorite::Unstarred
            },
            metadata: AlbumMetadata::default(),
            last_played: None,
        })
    }

    pub(super) fn album_detail(&self, id: &AlbumId) -> Result<AlbumDetail, SubsonicError> {
        if self.refusing_albums.load(Ordering::SeqCst) {
            return Err(SubsonicError::Request(RequestError::Connection));
        }
        let index = id
            .as_ref()
            .trim_start_matches("album-")
            .parse()
            .unwrap_or_default();

        let mut tracks = Self::first_tracks(id, self.tracks_per_album)?;
        if self.kind == AlbumKind::Reissue {
            for track in &mut tracks {
                track.disc_number = Some(Self::reissue_disc(track.track_number));
            }
        }
        if self.track_covers {
            for track in &mut tracks {
                track.cover_art = Some(Self::track_cover(&track.id)?);
            }
        }
        if self.titles == TrackTitles::Long {
            for track in &mut tracks {
                LONG_TRACK_TITLE.clone_into(&mut track.title);
            }
        }
        let album = self.counted(Self::album(index)?);
        Ok(AlbumDetail {
            album: match self.kind {
                AlbumKind::Solo => album,
                AlbumKind::Duet => Self::duet(album)?,
                AlbumKind::Reissue => Self::reissue(album),
            },
            tracks,
        })
    }
}
