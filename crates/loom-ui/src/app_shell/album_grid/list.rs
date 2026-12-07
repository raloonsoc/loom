use std::ops::Range;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, ElementId, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, ScrollStrategy, SharedString, StatefulInteractiveElement, Styled,
    TestSupportExt, div, px,
};
use loom_domain::AlbumLayout;

use super::{AlbumGrid, OpenAlbum};
use crate::app_shell::action_menu::MenuTarget;
use crate::app_shell::album_detail::format_duration;
use crate::app_shell::album_tile::{TileShape, render_cover};
use crate::app_shell::playing_mark::render_playing_mark;
use crate::assets::IconName;
use crate::theme::palette;

pub(super) const LIST_ROWS_ID: &str = "album-list";
const ROW_ID_PREFIX: &str = "album-row";
const SONG_SINGULAR: &str = "song";
const SONG_PLURAL: &str = "songs";

const ROW_HEIGHT: f32 = 56.0;
const ROW_PADDING_X: f32 = 8.0;
const ROW_GAP: f32 = 14.0;
const ROW_RADIUS: f32 = 8.0;
const COVER_SIZE: f32 = 40.0;
const TEXT_GAP: f32 = 2.0;
const NAME_SIZE: f32 = 14.0;
const DETAIL_SIZE: f32 = 13.0;
const YEAR_WIDTH: f32 = 56.0;
const SONGS_WIDTH: f32 = 88.0;
const DURATION_WIDTH: f32 = 64.0;
const PLAYING_MARK_GAP: f32 = 6.0;

pub(in crate::app_shell) fn album_row_id(index: usize) -> ElementId {
    (ROW_ID_PREFIX, index).into()
}

fn song_count(count: u32) -> SharedString {
    let noun = if count == 1 {
        SONG_SINGULAR
    } else {
        SONG_PLURAL
    };
    format!("{count} {noun}").into()
}

impl AlbumGrid {
    pub(in crate::app_shell) fn set_layout(&mut self, layout: AlbumLayout, cx: &mut Context<Self>) {
        if self.layout == layout {
            return;
        }
        self.layout = layout;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    pub(super) fn render_list_rows(
        &mut self,
        rows: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        rows.map(|index| self.render_list_row(index, cx)).collect()
    }

    fn render_list_row(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let cover = self
            .cards
            .get(index)
            .and_then(|card| card.cover_art.clone())
            .and_then(|id| self.cover(&id, cx));
        let Some(card) = self.cards.get(index) else {
            return div().into_any_element();
        };
        let album = card.id.clone();
        let (menu, target) = (
            self.menu.clone(),
            MenuTarget::Album(Box::new(card.album.clone())),
        );
        let playing = self
            .now_playing
            .as_ref()
            .filter(|now| now.album == album)
            .map(|now| now.state);
        let year: Option<SharedString> = card.album.year.map(|year| year.to_string().into());
        let songs = card.album.track_count.map(song_count);
        let duration: Option<SharedString> = card
            .album
            .duration
            .map(|duration| format_duration(duration).into());
        let detail = |width: f32, text: Option<SharedString>| {
            div()
                .w(px(width))
                .flex_none()
                .text_size(px(DETAIL_SIZE))
                .text_color(palette(cx).muted_text)
                .children(text)
        };

        div()
            .id(album_row_id(index))
            .test_support()
            .h(px(ROW_HEIGHT))
            .px(px(ROW_PADDING_X))
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .rounded(px(ROW_RADIUS))
            .cursor_pointer()
            .hover(|style| style.bg(palette(cx).hover_background))
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenAlbum(album.clone()))))
            .on_mouse_down(
                MouseButton::Right,
                move |event: &MouseDownEvent, window, cx| {
                    menu.update(cx, |menu, cx| {
                        menu.open(target.clone(), event.position, window, cx);
                    });
                },
            )
            .child(render_cover(
                cover,
                IconName::Album,
                px(COVER_SIZE),
                TileShape::Square,
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(TEXT_GAP))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(PLAYING_MARK_GAP))
                            .when_some(playing, |title, state| {
                                title.child(render_playing_mark(state, cx))
                            })
                            .child(
                                div()
                                    .text_size(px(NAME_SIZE))
                                    .truncate()
                                    .child(card.name.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(DETAIL_SIZE))
                            .text_color(palette(cx).muted_text)
                            .truncate()
                            .child(card.artist.clone()),
                    ),
            )
            .child(detail(YEAR_WIDTH, year))
            .child(detail(SONGS_WIDTH, songs))
            .child(detail(DURATION_WIDTH, duration).flex().justify_end())
            .into_any_element()
    }
}
