use gpui_kit::component::Icon;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ObjectFit, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, StyledImage, TestSupportExt, div, img, px, svg,
};

use super::{AlbumPage, LoadedAlbum, SUMMARY_SEPARATOR, heart_icon};
use crate::app_shell::album_tile::OpenArtist;
use crate::app_shell::rating_stars::render_rating_stars;
use crate::assets::IconName;
use crate::theme::palette;

pub(super) const PLAY_ID: &str = "album-play";
pub(super) const SHUFFLE_ID: &str = "album-shuffle";
pub(in crate::app_shell) const ALBUM_HEART_ID: &str = "album-heart";
const ALBUM_RATING_ID: &str = "album-rating";
pub(super) const ARTIST_AVATAR_ID: &str = "album-artist-avatar";
pub(in crate::app_shell) const ARTIST_LINK_ID: &str = "album-artist-link";
const EYEBROW: &str = "ALBUM";
const PLAY_LABEL: &str = "Play";
const SHUFFLE_LABEL: &str = "Shuffle";

const HEADER_GAP: f32 = 28.0;
const HEADER_BOTTOM: f32 = 32.0;
const COVER_SIZE: f32 = 196.0;
const COVER_RADIUS: f32 = 10.0;
const PLACEHOLDER_ICON_SIZE: f32 = 40.0;
const EYEBROW_SIZE: f32 = 11.0;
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
                            .text_size(px(EYEBROW_SIZE))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(palette(cx).muted_text)
                            .child(EYEBROW),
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
            .when_some(album.artist.clone(), |info, artist| {
                let artist_id = album.album.artists.primary_id().cloned();
                info.child(
                    div()
                        .id(ARTIST_LINK_ID)
                        .test_support()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette(cx).text)
                        .when_some(artist_id, |link, id| {
                            link.cursor_pointer()
                                .hover(Styled::underline)
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(OpenArtist(id.clone()));
                                }))
                        })
                        .child(artist),
                )
                .child(SUMMARY_SEPARATOR)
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
    use crate::app_shell::album_grid::card_id;
    use crate::app_shell::test_support::{
        ALBUM_WITH_ARTIST_ART, ALBUM_WITH_MISSING_ARTIST, ALBUM_WITHOUT_ARTIST_ART, FakeConnector,
        click, open_shell, saved_server,
    };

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
}
