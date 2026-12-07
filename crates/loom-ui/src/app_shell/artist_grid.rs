use std::ops::Range;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, AppContext, Context, ElementId, Entity, EventEmitter, FontWeight, IntoElement,
    ParentElement, Pixels, Render, SharedString, Styled, Subscription, Task,
    UniformListScrollHandle, Window, div, px, uniform_list,
};
use loom_domain::Artist;
use loom_subsonic::SubsonicError;

use super::album_grid::{COLUMN_GAP, ROW_GAP, grid_layout};
use super::album_tile::{OpenArtist, Tile, TileShape, artist_subtitle, render_tile};
use super::cover_cache::CoverCache;
use super::page_section::render_status;
use crate::assets::IconName;
use crate::music_library::MusicLibrary;
use crate::theme::palette;

const LIST_ID: &str = "artist-grid";
const TILE_PREFIX: &str = "artist-tile";
const TITLE: &str = "Artists";
const LOADING_LABEL: &str = "Loading artists…";
pub(super) const FAILED_LABEL: &str = "Couldn't load the artists from the server.";
const EMPTY_LABEL: &str = "This server has no artists.";
const ARTIST_NOUNS: (&str, &str) = ("artist", "artists");

const PAGE_PADDING: f32 = 40.0;
const HEADER_GAP: f32 = 4.0;
const HEADER_BOTTOM: f32 = 24.0;
const TITLE_SIZE: f32 = 32.0;
const SUBTITLE_SIZE: f32 = 14.0;
const MIN_TILE_WIDTH: f32 = 160.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArtistLoad {
    Loading,
    Ready,
    Failed,
}

pub(super) struct ArtistGrid {
    library: Arc<dyn MusicLibrary>,
    covers: Entity<CoverCache>,
    pub(super) artists: Vec<Artist>,
    load: ArtistLoad,
    scroll: UniformListScrollHandle,
    loading: Task<()>,
    _covers_changed: Subscription,
}

impl EventEmitter<OpenArtist> for ArtistGrid {}

pub(super) fn tile_id(index: usize) -> ElementId {
    (TILE_PREFIX, index).into()
}

impl ArtistGrid {
    pub(super) fn new(
        library: Arc<dyn MusicLibrary>,
        covers: Entity<CoverCache>,
        cx: &mut Context<Self>,
    ) -> Self {
        let covers_changed = cx.observe(&covers, |_, _, cx| cx.notify());
        let loading = Self::load(Arc::clone(&library), cx);
        Self {
            library,
            covers,
            artists: Vec::new(),
            load: ArtistLoad::Loading,
            scroll: UniformListScrollHandle::new(),
            loading,
            _covers_changed: covers_changed,
        }
    }

    fn load(library: Arc<dyn MusicLibrary>, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |grid, cx| {
            let result = cx.background_spawn(async move { library.artists() }).await;
            if grid.update(cx, |grid, cx| grid.show(result, cx)).is_err() {
                tracing::debug!("the artist grid closed before the artists loaded");
            }
        })
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        self.loading = Self::load(Arc::clone(&self.library), cx);
    }

    fn show(&mut self, result: Result<Vec<Artist>, SubsonicError>, cx: &mut Context<Self>) {
        match result {
            Ok(artists) => {
                self.artists = artists;
                self.load = ArtistLoad::Ready;
            }
            Err(error) => {
                tracing::warn!(%error, "could not load the artists");
                if self.load != ArtistLoad::Ready {
                    self.load = ArtistLoad::Failed;
                }
            }
        }
        cx.notify();
    }

    pub(super) fn status(&self) -> Option<&'static str> {
        match (self.load, self.artists.is_empty()) {
            (ArtistLoad::Ready, false) => None,
            (ArtistLoad::Loading, _) => Some(LOADING_LABEL),
            (ArtistLoad::Failed, _) => Some(FAILED_LABEL),
            (ArtistLoad::Ready, true) => Some(EMPTY_LABEL),
        }
    }

    fn render_rows(
        &self,
        range: Range<usize>,
        columns: usize,
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        range
            .map(|line| {
                let start = line * columns;
                let end = (start + columns).min(self.artists.len());
                let tiles = (start..end)
                    .filter_map(|index| self.render_artist(index, width, cx))
                    .collect::<Vec<_>>();
                div()
                    .flex()
                    .gap(px(COLUMN_GAP))
                    .pb(px(ROW_GAP))
                    .children(tiles)
                    .into_any_element()
            })
            .collect()
    }

    fn render_artist(
        &self,
        index: usize,
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let artist = self.artists.get(index)?;
        let cover = artist
            .cover_art
            .as_ref()
            .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)));
        let id = artist.id.clone();
        Some(render_tile(
            Tile {
                id: tile_id(index),
                name: artist.name.clone().into(),
                subtitle: artist_subtitle(artist.album_count),
                cover,
                placeholder: IconName::Artist,
                shape: TileShape::Round,
            },
            width,
            cx.listener(move |_, _, _, cx| cx.emit(OpenArtist(id.clone()))),
            None,
            cx,
        ))
    }

    fn render_header(&self, cx: &Context<Self>) -> impl IntoElement {
        let subtitle = if self.status().is_some() {
            SharedString::default()
        } else {
            let count = self.artists.len();
            let noun = if count == 1 {
                ARTIST_NOUNS.0
            } else {
                ARTIST_NOUNS.1
            };
            format!("{count} {noun}").into()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(HEADER_GAP))
            .pb(px(HEADER_BOTTOM))
            .child(
                div()
                    .text_size(px(TITLE_SIZE))
                    .font_weight(FontWeight::BOLD)
                    .child(TITLE),
            )
            .child(
                div()
                    .text_size(px(SUBTITLE_SIZE))
                    .text_color(palette(cx).muted_text)
                    .child(subtitle),
            )
    }
}

impl Render for ArtistGrid {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (columns, width) = grid_layout(window, MIN_TILE_WIDTH);
        let columns = usize::from(columns);
        let body = match self.status() {
            Some(message) => render_status(message, cx),
            None => uniform_list(
                LIST_ID,
                self.artists.len().div_ceil(columns),
                cx.processor(move |grid, range, _window, cx| {
                    grid.render_rows(range, columns, width, cx)
                }),
            )
            .track_scroll(&self.scroll)
            .flex_1()
            .into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .p(px(PAGE_PADDING))
            .pb_0()
            .bg(palette(cx).surface)
            .child(self.render_header(cx))
            .child(body)
    }
}

#[cfg(test)]
mod tests;
