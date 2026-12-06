use std::sync::Arc;

use gpui_kit::{AppContext, Context};
use loom_domain::Favorite;
use loom_subsonic::StarTarget;

use super::{AlbumPage, AlbumState};
use crate::assets::IconName;

pub(super) const fn heart_icon(favorite: Favorite) -> IconName {
    match favorite {
        Favorite::Starred => IconName::HeartFilled,
        Favorite::Unstarred => IconName::Heart,
    }
}

impl AlbumPage {
    pub(super) fn toggle_track_favorite(&mut self, index: usize, cx: &mut Context<Self>) {
        let AlbumState::Ready(album) = &mut self.state else {
            return;
        };
        let Some(track) = album.tracks.get_mut(index) else {
            return;
        };
        track.favorite = !track.favorite;
        let (target, favorite) = (StarTarget::Track(track.id.clone()), track.favorite);
        self.sync_favorite(target, favorite, cx);
    }

    pub(super) fn toggle_album_favorite(&mut self, cx: &mut Context<Self>) {
        let AlbumState::Ready(album) = &mut self.state else {
            return;
        };
        album.favorite = !album.favorite;
        let (target, favorite) = (StarTarget::Album(album.id.clone()), album.favorite);
        self.sync_favorite(target, favorite, cx);
    }

    fn sync_favorite(&self, target: StarTarget, favorite: Favorite, cx: &mut Context<Self>) {
        cx.notify();
        let library = Arc::clone(&self.library);
        cx.spawn(async move |page, cx| {
            let sent = target.clone();
            let result = cx
                .background_spawn(async move { library.set_favorite(&sent, favorite) })
                .await;
            let Err(error) = result else {
                return;
            };
            tracing::warn!(%error, "the server did not record the favorite");
            if page
                .update(cx, |page, cx| page.restore_favorite(&target, !favorite, cx))
                .is_err()
            {
                tracing::debug!("the album page closed before the favorite was restored");
            }
        })
        .detach();
    }

    fn restore_favorite(
        &mut self,
        target: &StarTarget,
        favorite: Favorite,
        cx: &mut Context<Self>,
    ) {
        let AlbumState::Ready(album) = &mut self.state else {
            return;
        };
        match target {
            StarTarget::Album(id) if *id == album.id => album.favorite = favorite,
            StarTarget::Track(id) => album
                .tracks
                .iter_mut()
                .filter(|track| track.id == *id)
                .for_each(|track| track.favorite = favorite),
            StarTarget::Album(_) => return,
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::TestAppContext;
    use gpui_kit::test::TestWindowExt;
    use loom_domain::{AlbumId, TrackId};

    use super::*;
    use crate::app_shell::album_detail::header::ALBUM_HEART_ID;
    use crate::app_shell::album_detail::tracks::{heart_id, track_id};
    use crate::app_shell::test_support::{
        FakeConnector, FakeLibrary, OpenedAlbum, STARRED_TRACK, click, open_first_album,
        open_first_album_from,
    };

    const FIRST_ALBUM: &str = "album-0";

    fn favorite_of(opened: &OpenedAlbum, cx: &TestAppContext, index: usize) -> Option<Favorite> {
        let page = opened.album_page(cx)?;
        cx.read(|cx| match &page.read(cx).state {
            AlbumState::Ready(album) => album.tracks.get(index).map(|track| track.favorite),
            AlbumState::Loading | AlbumState::Failed => None,
        })
    }

    fn click_heart(opened: &OpenedAlbum, cx: &mut TestAppContext, position: usize) -> bool {
        let clicked = cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window.hover(track_id(position), cx);
            window.render_frame(cx);
            window.click(heart_id(position), cx);
        });
        clicked.is_ok()
    }

    fn track_target(index: usize) -> Option<StarTarget> {
        TrackId::try_from(format!("{FIRST_ALBUM}-track-{index}"))
            .ok()
            .map(StarTarget::Track)
    }

    #[gpui::test]
    fn starring_a_track_fills_its_heart_and_calls_the_server(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click_heart(&opened, cx, 0));
        assert_eq!(favorite_of(&opened, cx, 0), Some(Favorite::Starred));
        cx.run_until_parked();

        assert_eq!(
            opened.connector.library.favorite_changes(),
            track_target(0)
                .map(|target| (target, Favorite::Starred))
                .into_iter()
                .collect::<Vec<_>>()
        );
        assert_eq!(favorite_of(&opened, cx, 0), Some(Favorite::Starred));
        assert!(
            opened.connector.player.commands().is_empty(),
            "the heart does not play the track"
        );
    }

    #[gpui::test]
    fn a_failed_star_rolls_the_heart_back(cx: &mut TestAppContext) {
        let connector = Arc::new(FakeConnector::with_library(
            FakeLibrary::rejecting_favorites(),
        ));
        let opened = open_first_album_from(cx, connector);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click_heart(&opened, cx, 0));
        cx.run_until_parked();

        assert_eq!(favorite_of(&opened, cx, 0), Some(Favorite::Unstarred));
    }

    #[gpui::test]
    fn starred_tracks_load_with_a_filled_heart_and_unstar_on_click(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };
        assert_eq!(
            favorite_of(&opened, cx, STARRED_TRACK),
            Some(Favorite::Starred)
        );

        assert!(click(cx, opened.window, heart_id(STARRED_TRACK)).is_some());

        assert_eq!(
            opened.connector.library.favorite_changes(),
            track_target(STARRED_TRACK)
                .map(|target| (target, Favorite::Unstarred))
                .into_iter()
                .collect::<Vec<_>>()
        );
    }

    #[gpui::test]
    fn the_header_heart_stars_the_album(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, ALBUM_HEART_ID).is_some());

        assert_eq!(
            opened.connector.library.favorite_changes(),
            AlbumId::try_from(FIRST_ALBUM)
                .ok()
                .map(|album| (StarTarget::Album(album), Favorite::Starred))
                .into_iter()
                .collect::<Vec<_>>()
        );
    }
}
