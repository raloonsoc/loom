use std::num::NonZeroU32;

use loom_domain::{
    Album, AlbumDetail, AlbumId, Artist, ArtistDetail, ArtistId, ArtistInfo, Bookmark, CoverArtId,
    DirectoryId, Favorite, FolderContents, Genre, LibraryItems, Lyrics, MusicFolder, MusicFolderId,
    Playlist, PlaylistDetail, PlaylistId, PodcastChannel, PodcastChannelId, PodcastEpisode,
    PodcastEpisodeId, RadioStation, Rating, SavedQueue, ScanPermission, ScanStatus, SearchQuery,
    Share, ShareTarget, Submission, Track, TrackCount, TrackId,
};
use loom_subsonic::{
    AlbumListType, Page, PlaylistChanges, RandomSongFilter, SearchPages, SongCount, StarTarget,
    SubsonicClient, SubsonicError,
};

pub trait MusicLibrary: Send + Sync {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not answer or rejects
    /// the saved credentials.
    fn reach(&self) -> Result<(), SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the page cannot be fetched.
    fn albums(&self, list: &AlbumListType, page: Page) -> Result<Vec<Album>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the genres cannot be fetched.
    fn genres(&self) -> Result<Vec<Genre>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the music folders cannot be fetched.
    fn music_folders(&self) -> Result<Vec<MusicFolder>, SubsonicError>;

    fn set_music_folder(&self, folder: Option<MusicFolderId>);

    fn music_folder(&self) -> Option<MusicFolderId>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not browse by folder.
    fn folder_index(&self) -> Result<FolderContents, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the directory cannot be fetched.
    fn music_directory(&self, id: &DirectoryId) -> Result<FolderContents, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not serve internet radio.
    fn radio_stations(&self) -> Result<Vec<RadioStation>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not serve podcasts.
    fn podcast_channels(&self) -> Result<Vec<PodcastChannel>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the channel's episodes cannot be fetched.
    fn podcast_episodes(&self, id: &PodcastChannelId)
    -> Result<Vec<PodcastEpisode>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the newest episodes cannot be fetched.
    fn newest_podcast_episodes(&self, count: u16) -> Result<Vec<PodcastEpisode>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the episode cannot be fetched.
    fn podcast_episode(&self, id: &PodcastEpisodeId) -> Result<PodcastEpisode, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not keep bookmarks.
    fn bookmarks(&self) -> Result<Vec<Bookmark>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the bookmark cannot be saved.
    fn save_bookmark(&self, bookmark: &Bookmark) -> Result<(), SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the bookmark cannot be deleted.
    fn delete_bookmark(&self, track: &TrackId) -> Result<(), SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not share links.
    fn shares(&self) -> Result<Vec<Share>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the share link cannot be created.
    fn create_share(&self, target: &ShareTarget) -> Result<Option<Share>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not report its scan status.
    fn scan_status(&self) -> Result<ScanStatus, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the scan cannot be started.
    fn start_scan(&self) -> Result<ScanStatus, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the user's roles cannot be fetched.
    fn scan_permission(&self) -> Result<ScanPermission, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not report its scan status.
    fn track_count(&self) -> Result<Option<TrackCount>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the album cannot be fetched.
    fn album(&self, id: &AlbumId) -> Result<AlbumDetail, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the artists cannot be fetched.
    fn artists(&self) -> Result<Vec<Artist>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the artist cannot be fetched.
    fn artist(&self, id: &ArtistId) -> Result<ArtistDetail, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the artist's details cannot be fetched.
    fn artist_info(&self, artist: &ArtistId) -> Result<ArtistInfo, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the top songs cannot be fetched.
    fn top_songs(&self, artist_name: &str, count: SongCount) -> Result<Vec<Track>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the similar songs cannot be fetched.
    fn similar_songs(&self, track: &TrackId, count: SongCount)
    -> Result<Vec<Track>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the similar songs cannot be fetched.
    fn artist_similar_songs(
        &self,
        artist: &ArtistId,
        count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the random songs cannot be fetched.
    fn random_songs(
        &self,
        filter: &RandomSongFilter,
        count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not list its songs.
    fn songs(&self, page: Page) -> Result<Vec<Track>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the song cannot be loaded.
    fn song(&self, id: &TrackId) -> Result<Track, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the search cannot be run.
    fn search(
        &self,
        query: &SearchQuery,
        pages: SearchPages,
    ) -> Result<LibraryItems, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the starred items cannot be fetched.
    fn starred(&self) -> Result<LibraryItems, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the playlists cannot be fetched.
    fn playlists(&self) -> Result<Vec<Playlist>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the playlist cannot be fetched.
    fn playlist(&self, id: &PlaylistId) -> Result<PlaylistDetail, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not create the playlist.
    fn create_playlist(
        &self,
        name: &str,
        tracks: &[TrackId],
    ) -> Result<Option<PlaylistDetail>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not apply the changes.
    fn update_playlist(
        &self,
        id: &PlaylistId,
        changes: &PlaylistChanges,
    ) -> Result<(), SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not store the new order.
    fn replace_playlist_tracks(
        &self,
        id: &PlaylistId,
        tracks: &[TrackId],
    ) -> Result<(), SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not delete the playlist.
    fn delete_playlist(&self, id: &PlaylistId) -> Result<(), SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the cover art cannot be fetched.
    fn cover_art(&self, id: &CoverArtId, size: NonZeroU32) -> Result<Vec<u8>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not record the change.
    fn set_favorite(&self, target: &StarTarget, favorite: Favorite) -> Result<(), SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not record the rating.
    fn set_rating(&self, target: &StarTarget, rating: Rating) -> Result<(), SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the lyrics cannot be fetched.
    fn lyrics(&self, track: &Track) -> Result<Option<Lyrics>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not record the report.
    fn scrobble(&self, track: &TrackId, submission: &Submission) -> Result<(), SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the saved queue cannot be fetched.
    fn play_queue(&self) -> Result<Option<SavedQueue>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not store the queue.
    fn save_play_queue(&self, queue: &SavedQueue) -> Result<(), SubsonicError>;
}

impl MusicLibrary for SubsonicClient {
    fn reach(&self) -> Result<(), SubsonicError> {
        SubsonicClient::reach(self)
    }

    fn albums(&self, list: &AlbumListType, page: Page) -> Result<Vec<Album>, SubsonicError> {
        self.album_list(list, page)
    }

    fn genres(&self) -> Result<Vec<Genre>, SubsonicError> {
        SubsonicClient::genres(self)
    }

    fn music_folders(&self) -> Result<Vec<MusicFolder>, SubsonicError> {
        SubsonicClient::music_folders(self)
    }

    fn set_music_folder(&self, folder: Option<MusicFolderId>) {
        SubsonicClient::set_music_folder(self, folder);
    }

    fn music_folder(&self) -> Option<MusicFolderId> {
        SubsonicClient::music_folder(self)
    }

    fn folder_index(&self) -> Result<FolderContents, SubsonicError> {
        SubsonicClient::folder_index(self)
    }

    fn music_directory(&self, id: &DirectoryId) -> Result<FolderContents, SubsonicError> {
        SubsonicClient::music_directory(self, id)
    }

    fn radio_stations(&self) -> Result<Vec<RadioStation>, SubsonicError> {
        SubsonicClient::radio_stations(self)
    }

    fn podcast_channels(&self) -> Result<Vec<PodcastChannel>, SubsonicError> {
        SubsonicClient::podcast_channels(self)
    }

    fn podcast_episodes(
        &self,
        id: &PodcastChannelId,
    ) -> Result<Vec<PodcastEpisode>, SubsonicError> {
        SubsonicClient::podcast_episodes(self, id)
    }

    fn newest_podcast_episodes(&self, count: u16) -> Result<Vec<PodcastEpisode>, SubsonicError> {
        SubsonicClient::newest_podcast_episodes(self, count)
    }

    fn podcast_episode(&self, id: &PodcastEpisodeId) -> Result<PodcastEpisode, SubsonicError> {
        SubsonicClient::podcast_episode(self, id)
    }

    fn bookmarks(&self) -> Result<Vec<Bookmark>, SubsonicError> {
        SubsonicClient::bookmarks(self)
    }

    fn save_bookmark(&self, bookmark: &Bookmark) -> Result<(), SubsonicError> {
        SubsonicClient::save_bookmark(self, bookmark)
    }

    fn delete_bookmark(&self, track: &TrackId) -> Result<(), SubsonicError> {
        SubsonicClient::delete_bookmark(self, track)
    }

    fn shares(&self) -> Result<Vec<Share>, SubsonicError> {
        SubsonicClient::shares(self)
    }

    fn create_share(&self, target: &ShareTarget) -> Result<Option<Share>, SubsonicError> {
        SubsonicClient::create_share(self, target)
    }

    fn scan_status(&self) -> Result<ScanStatus, SubsonicError> {
        SubsonicClient::scan_status(self)
    }

    fn start_scan(&self) -> Result<ScanStatus, SubsonicError> {
        SubsonicClient::start_scan(self)
    }

    fn scan_permission(&self) -> Result<ScanPermission, SubsonicError> {
        SubsonicClient::scan_permission(self)
    }

    fn track_count(&self) -> Result<Option<TrackCount>, SubsonicError> {
        SubsonicClient::track_count(self)
    }

    fn album(&self, id: &AlbumId) -> Result<AlbumDetail, SubsonicError> {
        SubsonicClient::album(self, id)
    }

    fn artists(&self) -> Result<Vec<Artist>, SubsonicError> {
        SubsonicClient::artists(self)
    }

    fn artist(&self, id: &ArtistId) -> Result<ArtistDetail, SubsonicError> {
        SubsonicClient::artist(self, id)
    }

    fn artist_info(&self, artist: &ArtistId) -> Result<ArtistInfo, SubsonicError> {
        SubsonicClient::artist_info(self, artist)
    }

    fn top_songs(&self, artist_name: &str, count: SongCount) -> Result<Vec<Track>, SubsonicError> {
        SubsonicClient::top_songs(self, artist_name, count)
    }

    fn similar_songs(
        &self,
        track: &TrackId,
        count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        SubsonicClient::similar_songs(self, track, count)
    }

    fn artist_similar_songs(
        &self,
        artist: &ArtistId,
        count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        SubsonicClient::artist_similar_songs(self, artist, count)
    }

    fn random_songs(
        &self,
        filter: &RandomSongFilter,
        count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        SubsonicClient::random_songs(self, filter, count)
    }

    fn songs(&self, page: Page) -> Result<Vec<Track>, SubsonicError> {
        SubsonicClient::songs(self, page)
    }

    fn song(&self, id: &TrackId) -> Result<Track, SubsonicError> {
        SubsonicClient::song(self, id)
    }

    fn search(
        &self,
        query: &SearchQuery,
        pages: SearchPages,
    ) -> Result<LibraryItems, SubsonicError> {
        SubsonicClient::search(self, query, pages)
    }

    fn starred(&self) -> Result<LibraryItems, SubsonicError> {
        SubsonicClient::starred(self)
    }

    fn playlists(&self) -> Result<Vec<Playlist>, SubsonicError> {
        SubsonicClient::playlists(self)
    }

    fn playlist(&self, id: &PlaylistId) -> Result<PlaylistDetail, SubsonicError> {
        SubsonicClient::playlist(self, id)
    }

    fn create_playlist(
        &self,
        name: &str,
        tracks: &[TrackId],
    ) -> Result<Option<PlaylistDetail>, SubsonicError> {
        SubsonicClient::create_playlist(self, name, tracks)
    }

    fn update_playlist(
        &self,
        id: &PlaylistId,
        changes: &PlaylistChanges,
    ) -> Result<(), SubsonicError> {
        SubsonicClient::update_playlist(self, id, changes)
    }

    fn replace_playlist_tracks(
        &self,
        id: &PlaylistId,
        tracks: &[TrackId],
    ) -> Result<(), SubsonicError> {
        SubsonicClient::replace_playlist_tracks(self, id, tracks)
    }

    fn delete_playlist(&self, id: &PlaylistId) -> Result<(), SubsonicError> {
        SubsonicClient::delete_playlist(self, id)
    }

    fn cover_art(&self, id: &CoverArtId, size: NonZeroU32) -> Result<Vec<u8>, SubsonicError> {
        SubsonicClient::cover_art(self, id, Some(size))
    }

    fn set_favorite(&self, target: &StarTarget, favorite: Favorite) -> Result<(), SubsonicError> {
        SubsonicClient::set_favorite(self, target, favorite)
    }

    fn set_rating(&self, target: &StarTarget, rating: Rating) -> Result<(), SubsonicError> {
        SubsonicClient::set_rating(self, target, rating)
    }

    fn lyrics(&self, track: &Track) -> Result<Option<Lyrics>, SubsonicError> {
        SubsonicClient::lyrics(self, track)
    }

    fn scrobble(&self, track: &TrackId, submission: &Submission) -> Result<(), SubsonicError> {
        SubsonicClient::scrobble(self, track, submission)
    }

    fn play_queue(&self) -> Result<Option<SavedQueue>, SubsonicError> {
        SubsonicClient::play_queue(self)
    }

    fn save_play_queue(&self, queue: &SavedQueue) -> Result<(), SubsonicError> {
        SubsonicClient::save_play_queue(self, queue)
    }
}
