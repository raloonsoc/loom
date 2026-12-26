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
        self.toggle_favorite(owner, StarTarget::Track(track), fallback);
    }

    pub(super) fn toggle_album_favorite(
        &mut self,
        owner: PageId,
        album: AlbumId,
        fallback: Favorite,
    ) {
        self.toggle_favorite(owner, StarTarget::Album(album), fallback);
    }
}
