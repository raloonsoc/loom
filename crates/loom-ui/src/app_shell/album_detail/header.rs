use gpui_kit::component::Icon;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Context, FontWeight, IntoElement, ObjectFit, ParentElement, Styled, StyledImage, div, img, px,
    svg,
};

use loom_domain::Favorite;

use super::{AlbumPage, LoadedAlbum, SUMMARY_SEPARATOR, heart_icon};
use crate::assets::IconName;
use crate::theme::palette;

pub(super) const PLAY_ID: &str = "album-play";
pub(super) const SHUFFLE_ID: &str = "album-shuffle";
pub(super) const ALBUM_HEART_ID: &str = "album-heart";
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
                    .child(Self::render_info(album, cx))
                    .child(Self::render_actions(album.favorite, cx)),
            )
    }

    fn render_info(album: &LoadedAlbum, cx: &Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .text_size(px(SUMMARY_SIZE))
            .text_color(palette(cx).muted_text)
            .when_some(album.artist.clone(), |info, artist| {
                info.child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette(cx).text)
                        .child(artist),
                )
                .child(SUMMARY_SEPARATOR)
            })
            .child(album.details.clone())
    }

    fn render_actions(favorite: Favorite, cx: &Context<Self>) -> impl IntoElement {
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
    }
}
