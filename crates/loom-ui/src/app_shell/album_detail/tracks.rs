use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, div, px, svg,
};

use loom_domain::{Favorite, Rating, Track};

use super::menus::MORE_SIZE;
use super::release::disc_title;
use super::{AlbumPage, LoadedAlbum, TrackRow, heart_icon};
use crate::app_shell::playing_mark::render_playing_mark;
use crate::app_shell::rating_stars::render_rating_stars;
use crate::assets::IconName;
use crate::theme::palette;

const TRACK_ID_PREFIX: &str = "album-track";
const DURATION_ID_PREFIX: &str = "album-track-duration";
const CLOCK_HEADER_ID: &str = "album-duration-header";
const HEART_ID_PREFIX: &str = "album-track-heart";
const DISC_TITLE_ID_PREFIX: &str = "album-disc-title";
const RATING_ID_PREFIX: &str = "album-track-rating";
const ROW_GROUP: &str = "album-track-row";
const NUMBER_HEADER: &str = "#";
const TITLE_HEADER: &str = "TITLE";

const ROW_HEIGHT: f32 = 42.0;
const ROW_PADDING_X: f32 = 16.0;
const ROW_RADIUS: f32 = 8.0;
const NUMBER_WIDTH: f32 = 32.0;
const ROW_TEXT_SIZE: f32 = 14.0;
const HEADER_TEXT_SIZE: f32 = 11.0;
const CLOCK_SIZE: f32 = 13.0;
const ROW_PLAY_ICON_SIZE: f32 = 11.0;
const FEATURING_GAP: f32 = 6.0;
const HEART_SIZE: f32 = 14.0;
const HEART_GAP: f32 = 20.0;
const RATING_STAR_SIZE: f32 = 12.0;
const DISC_TITLE_TOP: f32 = 20.0;
const DISC_TITLE_BOTTOM: f32 = 6.0;
const DISC_TITLE_GAP: f32 = 8.0;
const DISC_TITLE_SIZE: f32 = 13.0;
const DISC_ICON_SIZE: f32 = 14.0;
const HIDDEN: f32 = 0.0;
const SHOWN: f32 = 1.0;

pub(super) fn disc_title_id(disc: u32) -> ElementId {
    (DISC_TITLE_ID_PREFIX, u64::from(disc)).into()
}

pub(in crate::app_shell) fn track_id(position: usize) -> (&'static str, usize) {
    (TRACK_ID_PREFIX, position)
}

fn duration_id(position: usize) -> (&'static str, usize) {
    (DURATION_ID_PREFIX, position)
}

pub(super) fn heart_id(position: usize) -> (&'static str, usize) {
    (HEART_ID_PREFIX, position)
}

fn rating_group(position: usize) -> String {
    format!("{RATING_ID_PREFIX}-{position}")
}

#[cfg(test)]
pub(super) fn track_star_id(position: usize, star: Rating) -> gpui_kit::ElementId {
    crate::app_shell::rating_stars::star_id(rating_group(position), star)
}

impl AlbumPage {
    pub(super) fn render_tracks(
        &self,
        album: &LoadedAlbum,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(ROW_HEIGHT))
                    .px(px(ROW_PADDING_X))
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(palette(cx).border)
                    .text_size(px(HEADER_TEXT_SIZE))
                    .text_color(palette(cx).muted_text)
                    .child(div().w(px(NUMBER_WIDTH)).child(NUMBER_HEADER))
                    .child(div().flex_1().child(TITLE_HEADER))
                    .child(
                        div().id(CLOCK_HEADER_ID).test_support().flex_none().child(
                            svg()
                                .path(IconName::Clock.path())
                                .size(px(CLOCK_SIZE))
                                .text_color(palette(cx).muted_text),
                        ),
                    )
                    .when(self.menu.is_some(), |header| {
                        header.child(div().w(px(MORE_SIZE)).flex_none())
                    }),
            )
            .children(self.render_rows(album, cx))
    }

    fn render_rows(&self, album: &LoadedAlbum, cx: &Context<Self>) -> Vec<AnyElement> {
        let mut rows = Vec::with_capacity(self.visible.len());
        let mut previous_disc = None;
        for (position, &index) in self.visible.iter().enumerate() {
            let (Some(row), Some(track)) = (album.rows.get(index), album.tracks.get(index)) else {
                continue;
            };
            if track.disc_number != previous_disc {
                previous_disc = track.disc_number;
                if let (Some(disc), Some(title)) = (
                    track.disc_number,
                    disc_title(&album.album.metadata, track.disc_number),
                ) {
                    rows.push(Self::render_disc_title(disc, title, cx));
                }
            }
            rows.push(self.render_row(position, index, row, track, cx));
        }
        rows
    }

    fn render_disc_title(disc: u32, title: &str, cx: &Context<Self>) -> AnyElement {
        div()
            .id(disc_title_id(disc))
            .test_support()
            .pt(px(DISC_TITLE_TOP))
            .pb(px(DISC_TITLE_BOTTOM))
            .px(px(ROW_PADDING_X))
            .flex()
            .items_center()
            .gap(px(DISC_TITLE_GAP))
            .text_size(px(DISC_TITLE_SIZE))
            .font_weight(FontWeight::MEDIUM)
            .text_color(palette(cx).muted_text)
            .child(
                svg()
                    .path(IconName::Album.path())
                    .size(px(DISC_ICON_SIZE))
                    .text_color(palette(cx).muted_text),
            )
            .child(SharedString::from(title.to_owned()))
            .into_any_element()
    }

    fn render_row(
        &self,
        position: usize,
        index: usize,
        row: &TrackRow,
        track: &Track,
        cx: &Context<Self>,
    ) -> AnyElement {
        let playing = self.is_playing(index);
        div()
            .id(track_id(position))
            .test_support()
            .group(ROW_GROUP)
            .h(px(ROW_HEIGHT))
            .px(px(ROW_PADDING_X))
            .flex()
            .items_center()
            .rounded(px(ROW_RADIUS))
            .text_size(px(ROW_TEXT_SIZE))
            .cursor_pointer()
            .map(|element| {
                if playing {
                    element.bg(palette(cx).positive_surface)
                } else {
                    element.hover(|style| style.bg(palette(cx).hover_background))
                }
            })
            .on_click(cx.listener(move |page, _, _, cx| page.play_from(index, cx)))
            .child(self.render_number(row, playing, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(FEATURING_GAP))
                    .child(
                        div()
                            .flex_none()
                            .max_w_full()
                            .truncate()
                            .when(playing, |title| {
                                title.text_color(palette(cx).playing_accent)
                            })
                            .child(row.title.clone()),
                    )
                    .when_some(row.featuring.clone(), |line, featuring| {
                        line.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(palette(cx).muted_text)
                                .child(featuring),
                        )
                    }),
            )
            .child(Self::render_rating(position, index, track.rating, cx))
            .child(Self::render_heart(position, index, track.favorite, cx))
            .child(
                div()
                    .id(duration_id(position))
                    .test_support()
                    .text_color(palette(cx).muted_text)
                    .font_features(self.tabular.clone())
                    .child(row.duration.clone()),
            )
            .map(|element| self.with_track_menu(element, index, ROW_GROUP, cx))
            .into_any_element()
    }

    fn render_rating(
        position: usize,
        index: usize,
        rating: Rating,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let page = cx.entity();
        div()
            .flex_none()
            .mr(px(HEART_GAP))
            .when(rating == Rating::Unrated, |stars| {
                stars
                    .opacity(HIDDEN)
                    .group_hover(ROW_GROUP, |style| style.opacity(SHOWN))
            })
            .child(render_rating_stars(
                &rating_group(position).into(),
                rating,
                RATING_STAR_SIZE,
                move |rating, _, cx| page.update(cx, |page, cx| page.rate_track(index, rating, cx)),
                cx,
            ))
    }

    fn render_heart(
        position: usize,
        index: usize,
        favorite: Favorite,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let starred = favorite == Favorite::Starred;
        div()
            .id(heart_id(position))
            .test_support()
            .flex_none()
            .mr(px(HEART_GAP))
            .cursor_pointer()
            .when(!starred, |heart| {
                heart
                    .opacity(HIDDEN)
                    .group_hover(ROW_GROUP, |style| style.opacity(SHOWN))
            })
            .on_click(cx.listener(move |page, _, _, cx| {
                cx.stop_propagation();
                page.toggle_track_favorite(index, cx);
            }))
            .child(
                svg()
                    .path(heart_icon(favorite).path())
                    .size(px(HEART_SIZE))
                    .text_color(if starred {
                        palette(cx).playing_accent
                    } else {
                        palette(cx).muted_text
                    }),
            )
    }

    fn render_number(&self, row: &TrackRow, playing: bool, cx: &Context<Self>) -> AnyElement {
        let cell = div()
            .relative()
            .w(px(NUMBER_WIDTH))
            .flex_none()
            .flex()
            .items_center();
        if let Some(now) = self.now_playing.as_ref().filter(|_| playing) {
            return cell
                .child(render_playing_mark(now.state))
                .into_any_element();
        }
        cell.child(
            div()
                .text_color(palette(cx).muted_text)
                .font_features(self.tabular.clone())
                .group_hover(ROW_GROUP, |style| style.opacity(HIDDEN))
                .child(row.number.clone()),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .opacity(HIDDEN)
                .group_hover(ROW_GROUP, |style| style.opacity(SHOWN))
                .child(
                    svg()
                        .path(IconName::Play.path())
                        .size(px(ROW_PLAY_ICON_SIZE))
                        .text_color(palette(cx).text),
                ),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::TestAppContext;

    use super::{CLOCK_HEADER_ID, duration_id};
    use crate::app_shell::test_support::{FakeConnector, bounds_of, open_first_album_from};

    #[gpui::test]
    fn the_clock_header_aligns_with_the_track_durations(cx: &mut TestAppContext) {
        let opened = open_first_album_from(cx, Arc::new(FakeConnector::default()));
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        let clock = bounds_of(cx, opened.window, CLOCK_HEADER_ID);
        let duration = bounds_of(cx, opened.window, duration_id(0));

        assert!(clock.is_some(), "the clock header shows");
        assert!(duration.is_some(), "the first duration shows");
        assert_eq!(
            clock.map(|bounds| bounds.right()),
            duration.map(|bounds| bounds.right())
        );
    }
}
