use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Task, Window, div, px,
};
use loom_domain::{ArtistDetail, ArtistId};

use super::album_grid::OpenAlbum;
use super::album_tile::{Tile, TileShape, render_cover, render_tile};
use super::cover_cache::CoverCache;
use crate::assets::IconName;
use crate::music_library::MusicLibrary;
use crate::theme::palette;

pub(super) const ALBUM_TILE_PREFIX: &str = "artist-album";
const PAGE_ID: &str = "artist-page";
const LOADING_LABEL: &str = "Loading artist…";
const FAILED_LABEL: &str = "Couldn't load this artist from the server.";
const ALBUM_SINGULAR: &str = "album";
const ALBUM_PLURAL: &str = "albums";

const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const HEADER_GAP: f32 = 24.0;
const HEADER_BOTTOM: f32 = 32.0;
const PORTRAIT_SIZE: f32 = 160.0;
const NAME_SIZE: f32 = 40.0;
const SUMMARY_SIZE: f32 = 14.0;
const STATUS_SIZE: f32 = 15.0;
const TILE_WIDTH: f32 = 160.0;
const TILE_GAP: f32 = 20.0;

enum ArtistState {
    Loading,
    Ready(ArtistDetail),
    Failed,
}

pub(super) struct ArtistPage {
    state: ArtistState,
    covers: Entity<CoverCache>,
    _loading: Task<()>,
    _covers_changed: Subscription,
}

impl EventEmitter<OpenAlbum> for ArtistPage {}

impl ArtistPage {
    pub(super) fn new(
        id: ArtistId,
        library: Arc<dyn MusicLibrary>,
        covers: Entity<CoverCache>,
        cx: &mut Context<Self>,
    ) -> Self {
        let loading = cx.spawn(async move |page, cx| {
            let result = cx
                .background_spawn(async move { library.artist(&id) })
                .await;
            let state = match result {
                Ok(detail) => ArtistState::Ready(detail),
                Err(error) => {
                    tracing::warn!(%error, "could not load the artist");
                    ArtistState::Failed
                }
            };
            if page
                .update(cx, |page, cx| {
                    page.state = state;
                    cx.notify();
                })
                .is_err()
            {
                tracing::debug!("the artist page closed before the artist loaded");
            }
        });
        let covers_changed = cx.observe(&covers, |_, _, cx| cx.notify());

        Self {
            state: ArtistState::Loading,
            covers,
            _loading: loading,
            _covers_changed: covers_changed,
        }
    }

    pub(super) fn title(&self) -> Option<SharedString> {
        match &self.state {
            ArtistState::Ready(detail) => Some(detail.artist.name.clone().into()),
            ArtistState::Loading | ArtistState::Failed => None,
        }
    }

    #[cfg(test)]
    pub(super) fn album_count(&self) -> usize {
        match &self.state {
            ArtistState::Ready(detail) => detail.albums.len(),
            ArtistState::Loading | ArtistState::Failed => 0,
        }
    }

    fn render_status(message: &'static str, cx: &App) -> AnyElement {
        div()
            .text_size(px(STATUS_SIZE))
            .text_color(palette(cx).muted_text)
            .child(message)
            .into_any_element()
    }

    fn render_detail(&self, detail: &ArtistDetail, cx: &mut Context<Self>) -> AnyElement {
        let portrait = detail
            .artist
            .cover_art
            .as_ref()
            .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)));
        let count = detail.albums.len();
        let noun = if count == 1 {
            ALBUM_SINGULAR
        } else {
            ALBUM_PLURAL
        };
        let tiles = detail
            .albums
            .iter()
            .enumerate()
            .map(|(position, album)| {
                let cover = album
                    .cover_art
                    .as_ref()
                    .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)));
                let id = album.id.clone();
                let page = cx.entity().downgrade();
                render_tile(
                    Tile {
                        id: (ALBUM_TILE_PREFIX, position).into(),
                        name: album.name.clone().into(),
                        subtitle: album
                            .year
                            .map_or_else(String::new, |year| year.to_string())
                            .into(),
                        cover,
                        placeholder: IconName::Album,
                        shape: TileShape::Square,
                    },
                    px(TILE_WIDTH),
                    move |_, _, cx| {
                        if let Some(page) = page.upgrade() {
                            page.update(cx, |_, cx| cx.emit(OpenAlbum(id.clone())));
                        }
                    },
                    cx,
                )
            })
            .collect::<Vec<_>>();

        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(HEADER_GAP))
                    .pb(px(HEADER_BOTTOM))
                    .child(render_cover(
                        portrait,
                        IconName::Artist,
                        px(PORTRAIT_SIZE),
                        TileShape::Round,
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(NAME_SIZE))
                                    .font_weight(FontWeight::BOLD)
                                    .child(detail.artist.name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(SUMMARY_SIZE))
                                    .text_color(palette(cx).muted_text)
                                    .child(format!("{count} {noun}")),
                            ),
                    ),
            )
            .child(div().flex().flex_wrap().gap(px(TILE_GAP)).children(tiles))
            .into_any_element()
    }
}

impl Render for ArtistPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.state {
            ArtistState::Loading => Self::render_status(LOADING_LABEL, cx),
            ArtistState::Failed => Self::render_status(FAILED_LABEL, cx),
            ArtistState::Ready(detail) => self.render_detail(detail, cx),
        };

        div()
            .id(PAGE_ID)
            .size_full()
            .overflow_y_scroll()
            .p(px(PAGE_PADDING))
            .pb(px(PAGE_BOTTOM_PADDING))
            .bg(palette(cx).surface)
            .child(body)
    }
}
