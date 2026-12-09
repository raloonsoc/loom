use std::ops::Range;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Pixels, SharedString, StatefulInteractiveElement, Styled, TestSupportExt, div,
    px, svg,
};
use loom_domain::PlaybackState;

use super::{
    AlbumGrid, AlbumLoad, COLUMN_GAP, NOW_PLAYING_TOGGLE_ID, OpenAlbum, ROW_GAP,
    SHUFFLE_LIBRARY_ID, card_artist_id, card_id,
};
use crate::app_shell::action_menu::MenuTarget;
use crate::app_shell::album_tile::{
    OpenArtist, TileShape, card_frame, ease_card, render_card_cover,
};
use crate::app_shell::header_button::render_header_button;
use crate::app_shell::instant_mix::MixSeed;
use crate::app_shell::playing_mark::render_playing_mark;
use crate::assets::IconName;
use crate::theme::palette;

const ARTIST_SIZE: f32 = 13.0;
const FAILED_LABEL: &str = "Couldn't load the albums from the server.";
const HEADER_ACTIONS_GAP: f32 = 8.0;
const HEADER_BOTTOM: f32 = 24.0;
const HEADER_GAP: f32 = 4.0;
const LOADING_LABEL: &str = "Loading albums…";
const NAME_SIZE: f32 = 14.0;
const PLAYING_MARK_GAP: f32 = 6.0;
const SHUFFLE_LIBRARY_LABEL: &str = "Shuffle library";
const SUBTITLE_SIZE: f32 = 14.0;
const TITLE_SIZE: f32 = 32.0;
const TITLE: &str = "Albums";
const TOGGLE_ICON_SIZE: f32 = 11.0;
const TOGGLE_INSET: f32 = 10.0;
const TOGGLE_SIZE: f32 = 28.0;

impl AlbumGrid {
    pub(super) fn render_rows(
        &mut self,
        rows: Range<usize>,
        columns: usize,
        card_width: Pixels,
        cx: &mut Context<Self>,
    ) -> Vec<impl IntoElement + use<>> {
        rows.map(|row| {
            let start = row * columns;
            let end = (start + columns).min(self.cards.len());
            div()
                .flex()
                .gap(px(COLUMN_GAP))
                .pb(px(ROW_GAP))
                .children((start..end).map(|index| self.render_card(index, card_width, cx)))
        })
        .collect()
    }

    fn render_card(
        &mut self,
        index: usize,
        card_width: Pixels,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let cover = self
            .cards
            .get(index)
            .and_then(|card| card.cover_art.clone())
            .and_then(|id| self.cover(&id, cx));
        let Some(card) = self.cards.get(index) else {
            return div().into_any_element();
        };
        let (album, name, artist) = (card.id.clone(), card.name.clone(), card.artist.clone());
        let artist_id = card.album.artists.primary_id().cloned();
        let playing = self
            .now_playing
            .as_ref()
            .filter(|now| now.album == album)
            .map(|now| now.state);

        let cover = render_card_cover(cover, IconName::Album, card_width, TileShape::Square, cx)
            .when_some(playing, |cover, state| {
                cover.child(self.render_now_playing_toggle(state, cx))
            });
        let menu = self.menu.clone();
        let target = MenuTarget::Album(Box::new(card.album.clone()));
        let card = div()
            .id(card_id(index))
            .test_support()
            .cursor_pointer()
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenAlbum(album.clone()))))
            .map(|card| card_frame(card, card_width))
            .child(cover)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(PLAYING_MARK_GAP))
                    .when_some(playing, |title, state| {
                        title.child(render_playing_mark(state))
                    })
                    .child(div().text_size(px(NAME_SIZE)).truncate().child(name)),
            )
            .child(
                div()
                    .id(card_artist_id(index))
                    .test_support()
                    .text_size(px(ARTIST_SIZE))
                    .text_color(palette(cx).muted_text)
                    .truncate()
                    .when_some(artist_id, |line, id| {
                        line.cursor_pointer()
                            .hover(Styled::underline)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.stop_propagation();
                                cx.emit(OpenArtist(id.clone()));
                            }))
                    })
                    .child(artist),
            )
            .on_mouse_down(
                MouseButton::Right,
                move |event: &MouseDownEvent, window, cx| {
                    menu.update(cx, |menu, cx| {
                        menu.open(target.clone(), event.position, window, cx);
                    });
                },
            );

        ease_card(card_id(index), card, cx)
    }

    fn render_now_playing_toggle(
        &self,
        state: PlaybackState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let icon = match state {
            PlaybackState::Playing | PlaybackState::Loading => IconName::Pause,
            PlaybackState::Paused | PlaybackState::Stopped => IconName::Play,
        };
        let player = self.player.clone();
        div()
            .id(NOW_PLAYING_TOGGLE_ID)
            .absolute()
            .left(px(TOGGLE_INSET))
            .bottom(px(TOGGLE_INSET))
            .size(px(TOGGLE_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_1()
            .border_color(palette(cx).glass_edge)
            .bg(palette(cx).accent)
            .shadow_sm()
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.stop_propagation();
                if let Some(player) = &player {
                    player.read(cx).toggle();
                }
            }))
            .test_support()
            .child(
                svg()
                    .path(icon.path())
                    .size(px(TOGGLE_ICON_SIZE))
                    .text_color(palette(cx).on_accent),
            )
    }

    pub(super) fn render_header(&self, cx: &Context<Self>) -> impl IntoElement {
        let subtitle = match self.load {
            AlbumLoad::Failed => SharedString::new_static(FAILED_LABEL),
            AlbumLoad::Loading if self.cards.is_empty() => SharedString::new_static(LOADING_LABEL),
            AlbumLoad::Loading | AlbumLoad::Complete => self.count_label.clone(),
        };

        div()
            .flex()
            .items_end()
            .justify_between()
            .pb(px(HEADER_BOTTOM))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(HEADER_GAP))
                    .child(
                        div()
                            .text_size(px(TITLE_SIZE))
                            .font_weight(FontWeight::BOLD)
                            .child(self.title().unwrap_or(SharedString::new_static(TITLE))),
                    )
                    .child(
                        div()
                            .text_size(px(SUBTITLE_SIZE))
                            .text_color(palette(cx).muted_text)
                            .child(subtitle),
                    ),
            )
            .when(self.filter.is_none(), |header| {
                header.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(HEADER_ACTIONS_GAP))
                        .children(self.render_shuffle_button(cx))
                        .child(self.render_sort_button(cx)),
                )
            })
    }
}

impl AlbumGrid {
    fn render_shuffle_button(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let mix = self.mix.clone()?;
        Some(render_header_button(
            SHUFFLE_LIBRARY_ID,
            IconName::Shuffle,
            SHUFFLE_LIBRARY_LABEL,
            move |_, _, cx| mix.update(cx, |mix, cx| mix.start(MixSeed::Library, cx)),
            cx,
        ))
    }
}
