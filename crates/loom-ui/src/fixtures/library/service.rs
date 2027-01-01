use super::{
    ALBUM_GENRES, ALBUM_WITH_ARTIST_ART, ALBUM_WITHOUT_ARTIST_ART, ARTIST_BIOGRAPHY,
    ARTIST_COVER_PREFIX, ARTIST_ID_PREFIX, CoverArtwork, FAKE_ARTISTS, FakeLibrary,
    FavoriteReplies, ONE_PIXEL_PNG, SIMILAR_ARTIST, covers,
};
use crate::MusicLibrary;
use crate::fixtures::connector::REQUESTS_TO_CONNECT;
use loom_domain::{
    Album, AlbumDetail, AlbumId, AlbumMetadata, Artist, ArtistCredits, ArtistDetail, ArtistId,
    ArtistInfo, Bookmark, CoverArtId, DirectoryId, Favorite, FolderContents, Genre, LibraryItems,
    Lyrics, MusicFolder, MusicFolderId, Playlist, PlaylistDetail, PlaylistId, PodcastChannel,
    PodcastChannelId, PodcastEpisode, PodcastEpisodeId, RadioStation, Rating, SavedQueue,
    ScanPermission, ScanStatus, SearchQuery, Share, ShareTarget, Submission, Track, TrackCount,
    TrackId,
};
use loom_subsonic::{
    AlbumListType, ErrorCode, Page, PlaylistChanges, RandomSongFilter, RequestError, SearchPages,
    SongCount, StarTarget, SubsonicError,
};
use std::num::NonZeroU32;
use std::sync::PoisonError;
use std::sync::atomic::Ordering;

const SECOND_COVER_ID: &str = "cover-1";
const THIRD_COVER_ID: &str = "cover-2";
const HTTP_SERVER_ERROR: u16 = 500;
const HTTP_NOT_FOUND: u16 = 404;

impl MusicLibrary for FakeLibrary {
    fn reach(&self) -> Result<(), SubsonicError> {
        for _ in 0..REQUESTS_TO_CONNECT {
            self.wait_for_the_answer();
        }
        self.answers()
    }

    fn albums(&self, list: &AlbumListType, page: Page) -> Result<Vec<Album>, SubsonicError> {
        self.wait_for_the_answer();
        self.answers()?;
        let request = {
            let mut requests = self
                .album_requests
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            requests.push(list.clone());
            requests.len() - 1
        };
        if self.failing_lists.contains(list)
            || self.fail_albums_after.is_some_and(|limit| request >= limit)
        {
            return Err(SubsonicError::Request(RequestError::HttpStatus(
                HTTP_SERVER_ERROR,
            )));
        }

        let order = self.album_orders.iter().find(|(kind, _)| kind == list);
        let default_order = 0..self.album_count();
        let indices: Box<dyn Iterator<Item = usize>> = match order {
            Some((_, indices)) => Box::new(indices.iter().copied()),
            None => Box::new(default_order),
        };
        indices
            .filter(|index| Self::lists(*index, list) && self.extras.holds_album(*index))
            .skip(usize::try_from(page.offset()).unwrap_or(usize::MAX))
            .take(usize::from(page.size()))
            .map(|index| {
                let album = self.counted(Self::album(index)?);
                Ok(match (index, self.first_album_release) {
                    (0, Some(release)) => Album {
                        metadata: AlbumMetadata {
                            original_release_date: Some(release),
                            ..album.metadata
                        },
                        ..album
                    },
                    _ => album,
                })
            })
            .collect()
    }

    fn similar_songs(
        &self,
        _track: &TrackId,
        _count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        self.wait_for_the_answer();
        self.mix()
    }

    fn artist_similar_songs(
        &self,
        _artist: &ArtistId,
        _count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        self.wait_for_the_answer();
        self.mix()
    }

    fn artist_info(&self, _artist: &ArtistId) -> Result<ArtistInfo, SubsonicError> {
        self.wait_for_the_answer();
        if !self.last_fm {
            return Ok(ArtistInfo::default());
        }
        Ok(ArtistInfo {
            biography: Some(ARTIST_BIOGRAPHY.to_owned()),
            similar_artists: vec![Artist {
                id: ArtistId::try_from(format!("{ARTIST_ID_PREFIX}{SIMILAR_ARTIST}"))?,
                name: format!("Artist {SIMILAR_ARTIST}"),
                album_count: Some(1),
                cover_art: None,
                favorite: Favorite::Unstarred,
            }],
            last_fm_url: None,
            music_brainz_id: None,
        })
    }

    fn top_songs(
        &self,
        _artist_name: &str,
        _count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        self.wait_for_the_answer();
        let tracks = self.mix()?;
        let Some(artists) = &self.top_song_artists else {
            return Ok(tracks);
        };
        let credits = ArtistCredits::new(None, artists.clone());
        Ok(tracks
            .into_iter()
            .map(|track| Track {
                artists: credits.clone(),
                ..track
            })
            .collect())
    }

    fn random_songs(
        &self,
        _filter: &RandomSongFilter,
        _count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        self.wait_for_the_answer();
        self.mix()
    }

    fn music_folders(&self) -> Result<Vec<MusicFolder>, SubsonicError> {
        self.wait_for_the_answer();
        Ok(self.extras.folders.clone())
    }

    fn set_music_folder(&self, folder: Option<MusicFolderId>) {
        self.extras.choose_folder(folder);
    }

    fn music_folder(&self) -> Option<MusicFolderId> {
        self.extras.chosen_folder()
    }

    fn folder_index(&self) -> Result<FolderContents, SubsonicError> {
        self.wait_for_the_answer();
        self.extras.directory(None)
    }

    fn music_directory(&self, id: &DirectoryId) -> Result<FolderContents, SubsonicError> {
        self.wait_for_the_answer();
        self.extras.directory(Some(id))
    }

    fn radio_stations(&self) -> Result<Vec<RadioStation>, SubsonicError> {
        self.wait_for_the_answer();
        self.extras.radio_stations()
    }

    fn podcast_channels(&self) -> Result<Vec<PodcastChannel>, SubsonicError> {
        self.wait_for_the_answer();
        self.extras.podcast_channels()
    }

    fn podcast_episodes(
        &self,
        id: &PodcastChannelId,
    ) -> Result<Vec<PodcastEpisode>, SubsonicError> {
        self.wait_for_the_answer();
        self.extras.podcast_episodes(id)
    }

    fn newest_podcast_episodes(&self, count: u16) -> Result<Vec<PodcastEpisode>, SubsonicError> {
        self.wait_for_the_answer();
        self.extras.newest_podcast_episodes(count)
    }

    fn podcast_episode(&self, id: &PodcastEpisodeId) -> Result<PodcastEpisode, SubsonicError> {
        self.wait_for_the_answer();
        self.extras.podcast_episode(id)
    }

    fn bookmarks(&self) -> Result<Vec<Bookmark>, SubsonicError> {
        self.wait_for_the_answer();
        self.extras.bookmarks()
    }

    fn save_bookmark(&self, bookmark: &Bookmark) -> Result<(), SubsonicError> {
        self.wait_for_the_answer();
        self.extras.save_bookmark(bookmark)
    }

    fn delete_bookmark(&self, track: &TrackId) -> Result<(), SubsonicError> {
        self.wait_for_the_answer();
        self.extras.delete_bookmark(track)
    }

    fn shares(&self) -> Result<Vec<Share>, SubsonicError> {
        self.wait_for_the_answer();
        self.extras.shares()
    }

    fn create_share(&self, target: &ShareTarget) -> Result<Option<Share>, SubsonicError> {
        self.wait_for_the_answer();
        self.extras.create_share(target)
    }

    fn scan_status(&self) -> Result<ScanStatus, SubsonicError> {
        self.wait_for_the_answer();
        self.extras.scan_status(self.track_count)
    }

    fn start_scan(&self) -> Result<ScanStatus, SubsonicError> {
        self.wait_for_the_answer();
        self.extras.start_scan()
    }

    fn scan_permission(&self) -> Result<ScanPermission, SubsonicError> {
        self.wait_for_the_answer();
        Ok(self.extras.scan_permission)
    }

    fn track_count(&self) -> Result<Option<TrackCount>, SubsonicError> {
        self.wait_for_the_answer();
        self.track_count
            .map(Some)
            .ok_or(SubsonicError::Request(RequestError::HttpStatus(
                HTTP_NOT_FOUND,
            )))
    }

    fn genres(&self) -> Result<Vec<Genre>, SubsonicError> {
        self.wait_for_the_answer();
        if !self.genres_available {
            return Ok(Vec::new());
        }

        Ok(ALBUM_GENRES
            .iter()
            .map(|name| Genre {
                name: (*name).to_owned(),
                album_count: u32::try_from(
                    (0..self.album_count())
                        .filter(|index| Self::album_genre(*index) == *name)
                        .count(),
                )
                .ok(),
                track_count: None,
            })
            .collect())
    }

    fn album(&self, id: &AlbumId) -> Result<AlbumDetail, SubsonicError> {
        self.wait_for_the_answer();
        self.album_detail(id)
    }

    fn songs(&self, page: Page) -> Result<Vec<Track>, SubsonicError> {
        self.wait_for_the_answer();
        self.listed_songs(page)
    }

    fn song(&self, id: &TrackId) -> Result<Track, SubsonicError> {
        self.wait_for_the_answer();
        self.found_song(id)
    }

    fn search(
        &self,
        query: &SearchQuery,
        _pages: SearchPages,
    ) -> Result<LibraryItems, SubsonicError> {
        self.wait_for_the_answer();
        self.search_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(query.clone());
        Self::search_results()
    }

    fn starred(&self) -> Result<LibraryItems, SubsonicError> {
        self.wait_for_the_answer();
        self.starred_items()
    }

    fn create_playlist(
        &self,
        name: &str,
        tracks: &[TrackId],
    ) -> Result<Option<PlaylistDetail>, SubsonicError> {
        self.wait_for_the_answer();
        self.fixture_create_playlist(name, tracks)
    }

    fn update_playlist(
        &self,
        id: &PlaylistId,
        changes: &PlaylistChanges,
    ) -> Result<(), SubsonicError> {
        self.wait_for_the_answer();
        self.fixture_update_playlist(id, changes)
    }

    fn replace_playlist_tracks(
        &self,
        id: &PlaylistId,
        tracks: &[TrackId],
    ) -> Result<(), SubsonicError> {
        self.wait_for_the_answer();
        self.fixture_replace_playlist_tracks(id, tracks)
    }

    fn delete_playlist(&self, id: &PlaylistId) -> Result<(), SubsonicError> {
        self.wait_for_the_answer();
        self.fixture_delete_playlist(id)
    }

    fn playlists(&self) -> Result<Vec<Playlist>, SubsonicError> {
        self.wait_for_the_answer();
        Ok(self
            .stored_playlists()
            .into_iter()
            .map(|detail| detail.playlist)
            .collect())
    }

    fn playlist(&self, id: &PlaylistId) -> Result<PlaylistDetail, SubsonicError> {
        self.wait_for_the_answer();
        self.fixture_playlist(id)
    }

    fn artists(&self) -> Result<Vec<Artist>, SubsonicError> {
        self.wait_for_the_answer();
        if self.offline.load(Ordering::SeqCst) {
            return Err(SubsonicError::Request(RequestError::Connection));
        }
        (0..FAKE_ARTISTS).map(Self::artist_named).collect()
    }

    fn artist(&self, id: &ArtistId) -> Result<ArtistDetail, SubsonicError> {
        self.wait_for_the_answer();
        let index = id
            .as_ref()
            .trim_start_matches(ARTIST_ID_PREFIX)
            .parse::<usize>()
            .unwrap_or(usize::MAX);
        let cover_art = match index {
            ALBUM_WITH_ARTIST_ART => Some(CoverArtId::try_from(format!(
                "{ARTIST_COVER_PREFIX}{index}"
            ))?),
            ALBUM_WITHOUT_ARTIST_ART => None,
            _ => {
                return Err(SubsonicError::Server {
                    code: ErrorCode::NotFound,
                    message: None,
                });
            }
        };
        Ok(ArtistDetail {
            artist: Artist {
                id: id.clone(),
                name: format!("Artist {index}"),
                album_count: None,
                cover_art,
                favorite: Favorite::Unstarred,
            },
            albums: (index..index + self.albums_per_artist)
                .map(Self::album)
                .collect::<Result<_, _>>()?,
        })
    }

    fn cover_art(&self, id: &CoverArtId, size: NonZeroU32) -> Result<Vec<u8>, SubsonicError> {
        self.wait_for_the_answer();
        self.answers()?;
        self.cover_sizes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert((id.clone(), size));
        let mut fetches = self
            .cover_fetches
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let count = fetches.entry(id.clone()).or_default();
        *count += 1;
        if *count <= self.missing_cover_fetches || self.refused_cover == Some(id.as_ref()) {
            return Err(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            });
        }

        let cover = match self.cover_artwork {
            CoverArtwork::Solid => ONE_PIXEL_PNG,
            CoverArtwork::Illustrated => match id.as_ref() {
                SECOND_COVER_ID => include_bytes!("cover-1.png").as_slice(),
                THIRD_COVER_ID => include_bytes!("cover-2.png").as_slice(),
                _ => include_bytes!("cover-0.png").as_slice(),
            },
            CoverArtwork::FullSize => return covers::draw(id, size),
        };
        Ok(cover.to_vec())
    }

    fn set_favorite(&self, target: &StarTarget, favorite: Favorite) -> Result<(), SubsonicError> {
        self.wait_for_the_answer();
        self.favorite_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((target.clone(), favorite));
        match self.favorite_replies {
            FavoriteReplies::Accept => Ok(()),
            FavoriteReplies::Reject => Err(SubsonicError::Server {
                code: ErrorCode::NotAuthorized,
                message: None,
            }),
        }
    }

    fn set_rating(&self, target: &StarTarget, rating: Rating) -> Result<(), SubsonicError> {
        self.wait_for_the_answer();
        self.rating_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((target.clone(), rating));
        match self.favorite_replies {
            FavoriteReplies::Accept => Ok(()),
            FavoriteReplies::Reject => Err(SubsonicError::Server {
                code: ErrorCode::NotAuthorized,
                message: None,
            }),
        }
    }

    fn lyrics(&self, track: &Track) -> Result<Option<Lyrics>, SubsonicError> {
        self.wait_for_the_answer();
        self.lyrics_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(track.id.clone());
        Ok(self.lyrics.clone())
    }

    fn scrobble(&self, track: &TrackId, submission: &Submission) -> Result<(), SubsonicError> {
        self.wait_for_the_answer();
        if self.offline.load(Ordering::SeqCst) {
            return Err(SubsonicError::Request(RequestError::Connection));
        }
        self.scrobbles
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((track.clone(), *submission));
        Ok(())
    }

    fn play_queue(&self) -> Result<Option<SavedQueue>, SubsonicError> {
        self.wait_for_the_answer();
        Ok(self
            .server_queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone())
    }

    fn save_play_queue(&self, queue: &SavedQueue) -> Result<(), SubsonicError> {
        self.wait_for_the_answer();
        self.queue_saves
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(queue.clone());
        *self
            .server_queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(queue.clone());
        Ok(())
    }
}
