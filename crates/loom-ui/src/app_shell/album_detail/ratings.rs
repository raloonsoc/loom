use gpui_kit::Context;
use loom_domain::Rating;
use loom_subsonic::StarTarget;

use super::{AlbumPage, AlbumState};
use crate::app_shell::annotation_sync::RatingChanged;

impl AlbumPage {
    pub(super) fn rate_track(&self, index: usize, rating: Rating, cx: &mut Context<Self>) {
        let AlbumState::Ready(album) = &self.state else {
            return;
        };
        let Some(track) = album.tracks.get(index) else {
            return;
        };
        let (target, previous) = (StarTarget::Track(track.id.clone()), track.rating);
        self.annotations
            .update(cx, |sync, cx| sync.rate(target, rating, previous, cx));
    }

    pub(super) fn rate_album(&self, rating: Rating, cx: &mut Context<Self>) {
        let AlbumState::Ready(album) = &self.state else {
            return;
        };
        let (target, previous) = (StarTarget::Album(album.id.clone()), album.album.rating);
        self.annotations
            .update(cx, |sync, cx| sync.rate(target, rating, previous, cx));
    }

    pub(super) fn apply_rating(&mut self, change: &RatingChanged, cx: &mut Context<Self>) {
        let AlbumState::Ready(album) = &mut self.state else {
            return;
        };
        let RatingChanged { target, rating } = change;
        let rating = *rating;
        match target {
            StarTarget::Album(id) if *id == album.id => album.album.rating = rating,
            StarTarget::Track(id) => album
                .tracks
                .iter_mut()
                .filter(|track| track.id == *id)
                .for_each(|track| track.rating = rating),
            StarTarget::Album(_) | StarTarget::Artist(_) => return,
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, TestAppContext};
    use loom_domain::{AlbumId, Rating, TrackId};
    use loom_subsonic::StarTarget;

    use crate::app_shell::album_detail::AlbumState;
    use crate::app_shell::album_detail::header::album_star_id;
    use crate::app_shell::album_detail::tracks::{track_id, track_star_id};
    use crate::app_shell::test_support::{
        FakeConnector, FakeLibrary, OpenedAlbum, click, open_first_album, open_first_album_from,
    };

    const FIRST_ALBUM: &str = "album-0";

    fn rating_of(opened: &OpenedAlbum, cx: &TestAppContext, index: usize) -> Option<Rating> {
        let page = opened.album_page(cx)?;
        cx.read(|cx| match &page.read(cx).state {
            AlbumState::Ready(album) => album.tracks.get(index).map(|track| track.rating),
            AlbumState::Loading | AlbumState::Failed => None,
        })
    }

    fn click_track_star(
        opened: &OpenedAlbum,
        cx: &mut TestAppContext,
        position: usize,
        star: Rating,
    ) -> bool {
        let clicked = cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window.hover(track_id(position), cx);
            window.render_frame(cx);
            window.click(track_star_id(position, star), cx);
        });
        cx.run_until_parked();
        clicked.is_ok()
    }

    fn track_target(index: usize) -> Option<StarTarget> {
        TrackId::try_from(format!("{FIRST_ALBUM}-track-{index}"))
            .ok()
            .map(StarTarget::Track)
    }

    #[gpui::test]
    fn rating_a_track_four_stars_shows_it_and_calls_the_server(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click_track_star(&opened, cx, 0, Rating::Four));

        assert_eq!(rating_of(&opened, cx, 0), Some(Rating::Four));
        assert_eq!(
            opened.connector.library.rating_changes(),
            track_target(0)
                .map(|target| (target, Rating::Four))
                .into_iter()
                .collect::<Vec<_>>()
        );
        assert!(
            opened.connector.player.commands().is_empty(),
            "rating does not play the track"
        );
    }

    #[gpui::test]
    fn clicking_the_current_star_clears_the_rating(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click_track_star(&opened, cx, 0, Rating::Two));
        assert!(click_track_star(&opened, cx, 0, Rating::Two));

        assert_eq!(rating_of(&opened, cx, 0), Some(Rating::Unrated));
    }

    #[gpui::test]
    fn a_failed_rating_rolls_the_stars_back(cx: &mut TestAppContext) {
        let connector = Arc::new(FakeConnector::with_library(
            FakeLibrary::rejecting_favorites(),
        ));
        let opened = open_first_album_from(cx, connector);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click_track_star(&opened, cx, 0, Rating::Five));

        assert_eq!(rating_of(&opened, cx, 0), Some(Rating::Unrated));
    }

    #[gpui::test]
    fn the_header_stars_rate_the_album(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, album_star_id(Rating::Three)).is_some());

        assert_eq!(
            opened.connector.library.rating_changes(),
            AlbumId::try_from(FIRST_ALBUM)
                .ok()
                .map(|album| (StarTarget::Album(album), Rating::Three))
                .into_iter()
                .collect::<Vec<_>>()
        );
    }
}
