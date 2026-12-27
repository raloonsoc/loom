use loom_domain::{AlbumId, Favorite, TrackId};
use loom_subsonic::StarTarget;

use super::super::Shell;
use super::super::library::PageId;

impl Shell {
    pub(super) fn toggle_track_favorite(
        &mut self,
        owner: PageId,
        track: TrackId,
        fallback: Favorite,
    ) {
        let target = StarTarget::Track(track);
        self.toggle_favorite(owner, &target, fallback);
    }

    pub(super) fn toggle_album_favorite(
        &mut self,
        owner: PageId,
        album: AlbumId,
        fallback: Favorite,
    ) {
        let target = StarTarget::Album(album);
        self.toggle_favorite(owner, &target, fallback);
    }
}
