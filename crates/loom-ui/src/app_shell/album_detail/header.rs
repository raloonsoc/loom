use gpui_kit::component::Icon;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ObjectFit, ParentElement, SharedString,
    Styled, StyledImage, TestSupportExt, div, img, px, svg,
};

use loom_domain::ExplicitStatus;

use super::{AlbumPage, LoadedAlbum, SUMMARY_SEPARATOR, heart_icon};
use crate::app_shell::artist_links::render_artist_links;
use crate::app_shell::rating_stars::render_rating_stars;
use crate::assets::IconName;
use crate::theme::palette;

pub(super) const PLAY_ID: &str = "album-play";
pub(super) const SHUFFLE_ID: &str = "album-shuffle";
pub(in crate::app_shell) const ALBUM_HEART_ID: &str = "album-heart";
const ALBUM_RATING_ID: &str = "album-rating";
pub(super) const ARTIST_AVATAR_ID: &str = "album-artist-avatar";
pub(in crate::app_shell) const ARTIST_LINK_ID: &str = "album-artist-link";
const EXPLICIT_BADGE: &str = "E";
pub(super) const EXPLICIT_BADGE_ID: &str = "album-explicit";
const PLAY_LABEL: &str = "Play";
const SHUFFLE_LABEL: &str = "Shuffle";

const HEADER_GAP: f32 = 28.0;
const HEADER_BOTTOM: f32 = 32.0;
const COVER_SIZE: f32 = 196.0;
const COVER_RADIUS: f32 = 10.0;
const PLACEHOLDER_ICON_SIZE: f32 = 40.0;
const EYEBROW_SIZE: f32 = 11.0;
const BADGE_GAP: f32 = 6.0;
const BADGE_PADDING_X: f32 = 4.0;
const BADGE_RADIUS: f32 = 3.0;
const TITLE_SIZE: f32 = 40.0;
const SUMMARY_SIZE: f32 = 15.0;
const INFO_GAP: f32 = 8.0;
const ACTIONS_TOP: f32 = 12.0;
const ACTIONS_GAP: f32 = 8.0;
const AVATAR_SIZE: f32 = 22.0;
const AVATAR_GAP: f32 = 8.0;
const RATING_STAR_SIZE: f32 = 16.0;
const RATING_GAP: f32 = 8.0;

#[cfg(test)]
pub(super) fn album_star_id(star: loom_domain::Rating) -> gpui_kit::ElementId {
    crate::app_shell::rating_stars::star_id(ALBUM_RATING_ID, star)
}

impl AlbumPage {
    pub(super) fn render_header(
        &self,
        album: &LoadedAlbum,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let cover = album
            .cover_art
            .as_ref()
            .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)));

        div()
            .flex()
            .items_end()
            .gap(px(HEADER_GAP))
            .pb(px(HEADER_BOTTOM))
            .child(
                div()
                    .size(px(COVER_SIZE))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(COVER_RADIUS))
                    .overflow_hidden()
                    .shadow_lg()
                    .bg(palette(cx).icon_surface)
                    .child(match cover {
                        Some(image) => img(image)
                            .size_full()
                            .rounded(px(COVER_RADIUS))
                            .object_fit(ObjectFit::Cover)
                            .into_any_element(),
                        None => svg()
                            .path(IconName::Album.path())
                            .size(px(PLACEHOLDER_ICON_SIZE))
                            .text_color(palette(cx).muted_text)
                            .into_any_element(),
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(INFO_GAP))
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(BADGE_GAP))
                            .text_size(px(EYEBROW_SIZE))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(palette(cx).muted_text)
                            .child(album.eyebrow.clone())
                            .when(
                                album.album.metadata.explicit_status == ExplicitStatus::Explicit,
                                |eyebrow| eyebrow.child(Self::render_explicit_badge(cx)),
                            ),
                    )
                    .child(
                        div()
                            .max_w_full()
                            .text_size(px(TITLE_SIZE))
                            .font_weight(FontWeight::BOLD)
                            .truncate()
                            .child(album.title.clone()),
                    )
                    .child(self.render_info(album, cx))
                    .child(self.render_actions(album, cx)),
            )
    }

    fn render_explicit_badge(cx: &Context<Self>) -> impl IntoElement {
        div()
            .id(EXPLICIT_BADGE_ID)
            .test_support()
            .px(px(BADGE_PADDING_X))
            .rounded(px(BADGE_RADIUS))
            .bg(palette(cx).icon_surface)
            .text_color(palette(cx).text)
            .font_weight(FontWeight::BOLD)
            .child(EXPLICIT_BADGE)
    }

    fn render_info(&self, album: &LoadedAlbum, cx: &mut Context<Self>) -> impl IntoElement {
        let avatar = album
            .artist_cover
            .as_ref()
            .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)));
        div()
            .flex()
            .items_center()
            .text_size(px(SUMMARY_SIZE))
            .text_color(palette(cx).muted_text)
            .when_some(avatar, |info, avatar| {
                info.child(
                    div()
                        .id(ARTIST_AVATAR_ID)
                        .test_support()
                        .size(px(AVATAR_SIZE))
                        .mr(px(AVATAR_GAP))
                        .flex_none()
                        .rounded_full()
                        .overflow_hidden()
                        .child(
                            img(avatar)
                                .size_full()
                                .rounded_full()
                                .object_fit(ObjectFit::Cover),
                        ),
                )
            })
            .when(album.album.artists.display.is_some(), |info| {
                info.child(
                    render_artist_links(ARTIST_LINK_ID, &album.album.artists, cx)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette(cx).text),
                )
                .child(div().flex_none().child(SUMMARY_SEPARATOR))
            })
            .child(album.details.clone())
    }

    fn render_actions(&self, album: &LoadedAlbum, cx: &Context<Self>) -> impl IntoElement {
        let favorite = album.favorite;
        let page = cx.entity();
        let stars = render_rating_stars(
            &SharedString::from(ALBUM_RATING_ID),
            album.album.rating,
            RATING_STAR_SIZE,
            move |rating, _, cx| page.update(cx, |page, cx| page.rate_album(rating, cx)),
            cx,
        );
        div()
            .pt(px(ACTIONS_TOP))
            .flex()
            .items_center()
            .gap(px(ACTIONS_GAP))
            .child(
                Button::new(PLAY_ID)
                    .primary()
                    .icon(Icon::empty().path(IconName::Play.path()))
                    .label(PLAY_LABEL)
                    .on_click(cx.listener(|page, _, _, cx| page.play_from(0, cx))),
            )
            .child(
                Button::new(SHUFFLE_ID)
                    .outline()
                    .icon(Icon::empty().path(IconName::Shuffle.path()))
                    .label(SHUFFLE_LABEL)
                    .on_click(cx.listener(|page, _, _, cx| page.shuffle(cx))),
            )
            .child(
                Button::new(ALBUM_HEART_ID)
                    .outline()
                    .icon(Icon::empty().path(heart_icon(favorite).path()))
                    .on_click(cx.listener(|page, _, _, cx| page.toggle_album_favorite(cx))),
            )
            .children(self.render_more_button(cx))
            .child(div().pl(px(RATING_GAP)).child(stars))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, TestAppContext};

    use super::*;
    use crate::app_shell::album_detail::AlbumState;
    use crate::app_shell::album_detail::tracks::{disc_title_id, track_id};
    use crate::app_shell::album_grid::card_id;
    use crate::app_shell::test_support::{
        ALBUM_WITH_ARTIST_ART, ALBUM_WITH_MISSING_ARTIST, ALBUM_WITHOUT_ARTIST_ART, FakeConnector,
        FakeLibrary, OpenedAlbum, REISSUE_LABEL, REISSUE_ORIGINAL_YEAR, click,
        open_first_album_from, open_shell, saved_server,
    };

    fn open_reissue(cx: &mut TestAppContext, library: FakeLibrary) -> Option<OpenedAlbum> {
        let opened = open_first_album_from(cx, Arc::new(FakeConnector::with_library(library)));
        cx.run_until_parked();
        opened
    }

    fn top(opened: &OpenedAlbum, cx: &mut TestAppContext, id: gpui::ElementId) -> Option<f32> {
        cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window
                .try_find(id)
                .map(|element| f32::from(element.bounds().origin.y))
        })
        .ok()
        .flatten()
    }

    fn texts(opened: &OpenedAlbum, cx: &TestAppContext) -> Option<(SharedString, SharedString)> {
        let page = opened.album_page(cx)?;
        cx.read(|cx| match &page.read(cx).state {
            AlbumState::Ready(album) => Some((album.eyebrow.clone(), album.details.clone())),
            AlbumState::Loading | AlbumState::Failed => None,
        })
    }

    fn open_album(cx: &mut TestAppContext, index: usize) -> Option<AnyWindowHandle> {
        let server = saved_server().ok()?;
        let (window, _shell) =
            open_shell(cx, Arc::new(FakeConnector::default()), Some(server)).ok()?;
        cx.run_until_parked();
        click(cx, window, card_id(index))?;
        Some(window)
    }

    fn shows(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) -> bool {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(id).is_some()
        })
        .unwrap_or(false)
    }

    #[gpui::test]
    fn the_artist_avatar_shows_when_the_artist_has_art(cx: &mut TestAppContext) {
        let window = open_album(cx, ALBUM_WITH_ARTIST_ART);
        assert!(window.is_some(), "the album opens");
        let Some(window) = window else { return };

        assert!(shows(cx, window, ARTIST_AVATAR_ID));
    }

    #[gpui::test]
    fn no_avatar_when_the_artist_has_no_art(cx: &mut TestAppContext) {
        let window = open_album(cx, ALBUM_WITHOUT_ARTIST_ART);
        assert!(window.is_some(), "the album opens");
        let Some(window) = window else { return };

        assert!(shows(cx, window, PLAY_ID), "the album loaded");
        assert!(!shows(cx, window, ARTIST_AVATAR_ID));
    }

    #[gpui::test]
    fn a_failing_artist_lookup_still_loads_the_album_without_an_avatar(cx: &mut TestAppContext) {
        let window = open_album(cx, ALBUM_WITH_MISSING_ARTIST);
        assert!(window.is_some(), "the album opens");
        let Some(window) = window else { return };

        assert!(shows(cx, window, PLAY_ID), "the album loaded");
        assert!(!shows(cx, window, ARTIST_AVATAR_ID));
    }

    #[gpui::test]
    fn a_multi_disc_album_shows_each_disc_title_above_its_tracks(cx: &mut TestAppContext) {
        let opened = open_reissue(cx, FakeLibrary::with_reissues());
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        let first_disc = top(&opened, cx, disc_title_id(1));
        let second_disc = top(&opened, cx, disc_title_id(2));
        let last_of_first = top(&opened, cx, track_id(2).into());
        let first_of_second = top(&opened, cx, track_id(3).into());
        let first_track = top(&opened, cx, track_id(0).into());

        assert!(
            first_disc
                .zip(first_track)
                .is_some_and(|(disc, track)| disc < track)
        );
        assert!(
            second_disc
                .zip(last_of_first)
                .is_some_and(|(disc, track)| disc > track)
        );
        assert!(
            second_disc
                .zip(first_of_second)
                .is_some_and(|(disc, track)| disc < track)
        );
    }

    #[gpui::test]
    fn a_reissue_shows_its_original_year_release_type_label_and_explicit_badge(
        cx: &mut TestAppContext,
    ) {
        let opened = open_reissue(cx, FakeLibrary::with_reissues());
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        let shown = texts(&opened, cx);
        assert!(shown.is_some(), "the album loaded");
        let Some((eyebrow, details)) = shown else {
            return;
        };
        assert_eq!(eyebrow.as_ref(), "ALBUM · COMPILATION");
        assert!(details.contains(&format!("Originally released {REISSUE_ORIGINAL_YEAR}")));
        assert!(details.contains(REISSUE_LABEL));
        assert!(shows(cx, opened.window, EXPLICIT_BADGE_ID));
    }

    #[gpui::test]
    fn an_album_without_extended_metadata_shows_no_empty_headers(cx: &mut TestAppContext) {
        let opened = open_reissue(cx, FakeLibrary::default());
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        let shown = texts(&opened, cx);
        assert!(shown.is_some(), "the album loaded");
        let Some((eyebrow, details)) = shown else {
            return;
        };
        assert_eq!(eyebrow.as_ref(), "ALBUM");
        assert!(!details.contains("Originally"));
        assert_eq!(top(&opened, cx, disc_title_id(1)), None);
        assert!(!shows(cx, opened.window, EXPLICIT_BADGE_ID));
    }
}
