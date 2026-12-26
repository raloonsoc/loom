use loom_domain::{AlbumId, Rating, TrackId};
use loom_subsonic::StarTarget;

use super::super::Shell;
use super::super::library::PageId;

impl Shell {
    pub(super) fn rate_track(
        &mut self,
        owner: PageId,
        track: TrackId,
        fallback: Rating,
        rating: Rating,
    ) {
        self.set_rating(owner, StarTarget::Track(track), fallback, rating);
    }

    pub(super) fn rate_album(
        &mut self,
        owner: PageId,
        album: AlbumId,
        fallback: Rating,
        rating: Rating,
    ) {
        self.set_rating(owner, StarTarget::Album(album), fallback, rating);
    }
}
