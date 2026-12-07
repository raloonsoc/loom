use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Task, Window, div, px,
};
use loom_domain::{ArtistDetail, ArtistId};
use loom_subsonic::SubsonicError;

use super::action_menu::ActionMenu;
use super::album_grid::OpenAlbum;
use super::album_tile::{AlbumSubtitle, TileShape, render_album_tiles, render_cover};
use super::cover_cache::CoverCache;
use super::header_button::render_header_button;
use super::instant_mix::{InstantMix, MixSeed};
use crate::assets::IconName;
use crate::music_library::MusicLibrary;
use crate::theme::palette;

pub(super) const ALBUM_TILE_PREFIX: &str = "artist-album";
const PAGE_ID: &str = "artist-page";
const LOADING_LABEL: &str = "Loading artist…";
const FAILED_LABEL: &str = "Couldn't load this artist from the server.";
const ALBUM_SINGULAR: &str = "album";
const ALBUM_PLURAL: &str = "albums";
pub(super) const START_MIX_ID: &str = "artist-start-mix";
const START_MIX_LABEL: &str = "Start mix";
const ACTIONS_TOP: f32 = 12.0;

const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const HEADER_GAP: f32 = 24.0;
const HEADER_BOTTOM: f32 = 32.0;
const PORTRAIT_SIZE: f32 = 160.0;
const NAME_SIZE: f32 = 40.0;
const SUMMARY_SIZE: f32 = 14.0;
const STATUS_SIZE: f32 = 15.0;

enum ArtistState {
    Loading,
    Ready(ArtistDetail),
    Failed,
}

pub(super) struct ArtistPage {
    id: ArtistId,
    library: Arc<dyn MusicLibrary>,
    state: ArtistState,
    covers: Entity<CoverCache>,
    menu: Option<Entity<ActionMenu>>,
    mix: Option<Entity<InstantMix>>,
    loading: Task<()>,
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
        let loading = Self::load(id.clone(), Arc::clone(&library), cx);
        let covers_changed = cx.observe(&covers, |_, _, cx| cx.notify());

        Self {
            id,
            library,
            state: ArtistState::Loading,
            covers,
            menu: None,
            mix: None,
            loading,
            _covers_changed: covers_changed,
        }
    }

    #[must_use]
    pub(super) fn with_menu(mut self, menu: Entity<ActionMenu>) -> Self {
        self.menu = Some(menu);
        self
    }

    #[must_use]
    pub(super) fn with_mix(mut self, mix: Entity<InstantMix>) -> Self {
        self.mix = Some(mix);
        self
    }

    fn render_mix_button(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let (mix, artist) = (self.mix.clone()?, self.id.clone());
        Some(div().pt(px(ACTIONS_TOP)).child(render_header_button(
            START_MIX_ID,
            IconName::Shuffle,
            START_MIX_LABEL,
            move |_, _, cx| {
                let seed = MixSeed::Artist(artist.clone());
                mix.update(cx, |mix, cx| mix.start(seed, cx));
            },
            cx,
        )))
    }

    fn load(id: ArtistId, library: Arc<dyn MusicLibrary>, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |page, cx| {
            let result = cx
                .background_spawn(async move { library.artist(&id) })
                .await;
            if page.update(cx, |page, cx| page.show(result, cx)).is_err() {
                tracing::debug!("the artist page closed before the artist loaded");
            }
        })
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        self.loading = Self::load(self.id.clone(), Arc::clone(&self.library), cx);
    }

    fn show(&mut self, result: Result<ArtistDetail, SubsonicError>, cx: &mut Context<Self>) {
        match result {
            Ok(detail) => self.state = ArtistState::Ready(detail),
            Err(error) => {
                tracing::warn!(%error, "could not load the artist");
                if !matches!(self.state, ArtistState::Ready(_)) {
                    self.state = ArtistState::Failed;
                }
            }
        }
        cx.notify();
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
        let tiles = render_album_tiles(
            ALBUM_TILE_PREFIX,
            &detail.albums,
            AlbumSubtitle::Year,
            &self.covers,
            self.menu.as_ref(),
            cx,
        );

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
                            )
                            .children(self.render_mix_button(cx)),
                    ),
            )
            .child(tiles)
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
