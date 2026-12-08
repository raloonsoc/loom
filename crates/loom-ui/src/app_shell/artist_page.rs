mod sections;

use std::sync::Arc;

use gpui_kit::component::Icon;
use gpui_kit::component::button::Button;
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Pixels, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div, px,
};
use loom_domain::{ArtistDetail, ArtistId, ArtistInfo, Track};
use loom_subsonic::{SongCount, StarTarget, SubsonicError};

use super::action_menu::ActionMenu;
use super::album_grid::OpenAlbum;
use super::album_tile::{OpenArtist, TileShape, render_cover, tile_width};
use super::annotation_sync::{AnnotationSync, FavoriteChanged, heart_icon};
use super::cover_cache::CoverCache;
use super::header_button::render_header_button;
use super::instant_mix::{InstantMix, MixSeed};
use super::player_bar::PlayerBar;
use super::track_table::{RowEditing, TableHeight, TrackTable};
use crate::assets::IconName;
use crate::music_library::MusicLibrary;
use crate::theme::palette;
#[cfg(test)]
pub(super) use sections::ArtistSection;

pub(super) const ALBUM_TILE_PREFIX: &str = "artist-album";
pub(super) const TOP_SONGS_LIST_ID: &str = "artist-top-songs";
const PAGE_ID: &str = "artist-page";
const LOADING_LABEL: &str = "Loading artist…";
const FAILED_LABEL: &str = "Couldn't load this artist from the server.";
const ALBUM_SINGULAR: &str = "album";
const ALBUM_PLURAL: &str = "albums";
pub(super) const START_MIX_ID: &str = "artist-start-mix";
const START_MIX_LABEL: &str = "Start mix";
pub(super) const ARTIST_HEART_ID: &str = "artist-heart";
const TOP_SONG_COUNT: u16 = 10;

const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const HEADER_GAP: f32 = 24.0;
const HEADER_BOTTOM: f32 = 32.0;
const HEADER_TEXT_GAP: f32 = 4.0;
const ACTIONS_TOP: f32 = 12.0;
const ACTIONS_GAP: f32 = 8.0;
const PORTRAIT_SIZE: f32 = 160.0;
const NAME_SIZE: f32 = 40.0;
const SUMMARY_SIZE: f32 = 14.0;
const STATUS_SIZE: f32 = 15.0;
const SECTION_GAP: f32 = 40.0;

enum ArtistState {
    Loading,
    Ready(ArtistDetail),
    Failed,
}

pub(super) struct ArtistPage {
    scroll: ScrollHandle,
    id: ArtistId,
    library: Arc<dyn MusicLibrary>,
    state: ArtistState,
    info: ArtistInfo,
    top_songs: Entity<TrackTable>,
    covers: Entity<CoverCache>,
    annotations: Entity<AnnotationSync>,
    menu: Option<Entity<ActionMenu>>,
    mix: Option<Entity<InstantMix>>,
    loading: [Task<()>; 2],
    _subscriptions: [Subscription; 4],
}

impl EventEmitter<OpenAlbum> for ArtistPage {}
impl EventEmitter<OpenArtist> for ArtistPage {}

impl ArtistPage {
    pub(super) fn new(
        id: ArtistId,
        library: Arc<dyn MusicLibrary>,
        covers: Entity<CoverCache>,
        annotations: Entity<AnnotationSync>,
        player: Option<Entity<PlayerBar>>,
        menu: Option<Entity<ActionMenu>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let top_songs = cx.new(|cx| {
            let table = TrackTable::new(TOP_SONGS_LIST_ID, TableHeight::Content, player, cx)
                .with_covers(covers.clone(), cx);
            match &menu {
                Some(menu) => table.with_menu(menu.clone(), RowEditing::Locked),
                None => table,
            }
        });
        let subscriptions = [
            cx.observe(&covers, |_, _, cx| cx.notify()),
            cx.observe(&top_songs, |_, _, cx| cx.notify()),
            cx.subscribe(&top_songs, |_, _, OpenArtist(id), cx| {
                cx.emit(OpenArtist(id.clone()));
            }),
            cx.subscribe(&annotations, |page, _, change: &FavoriteChanged, cx| {
                page.apply_favorite(change, cx);
            }),
        ];

        Self {
            scroll: ScrollHandle::new(),
            loading: [
                Self::load(id.clone(), Arc::clone(&library), cx),
                Self::load_info(id.clone(), Arc::clone(&library), cx),
            ],
            id,
            library,
            state: ArtistState::Loading,
            info: ArtistInfo::default(),
            top_songs,
            covers,
            annotations,
            menu,
            mix: None,
            _subscriptions: subscriptions,
        }
    }

    #[must_use]
    pub(super) fn with_mix(mut self, mix: Entity<InstantMix>) -> Self {
        self.mix = Some(mix);
        self
    }

    #[cfg(test)]
    pub(super) fn id(&self) -> &ArtistId {
        &self.id
    }

    fn load(id: ArtistId, library: Arc<dyn MusicLibrary>, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |page, cx| {
            let loader = Arc::clone(&library);
            let result = cx.background_spawn(async move { loader.artist(&id) }).await;
            let name = result
                .as_ref()
                .ok()
                .map(|detail| detail.artist.name.clone());
            if page.update(cx, |page, cx| page.show(result, cx)).is_err() {
                tracing::debug!("the artist page closed before the artist loaded");
                return;
            }
            let (Some(name), Ok(count)) = (name, SongCount::new(TOP_SONG_COUNT)) else {
                return;
            };
            let top_songs = cx
                .background_spawn(async move { library.top_songs(&name, count) })
                .await;
            if page
                .update(cx, |page, cx| page.show_top_songs(top_songs, cx))
                .is_err()
            {
                tracing::debug!("the artist page closed before the top songs loaded");
            }
        })
    }

    fn load_info(id: ArtistId, library: Arc<dyn MusicLibrary>, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |page, cx| {
            let result = cx
                .background_spawn(async move { library.artist_info(&id) })
                .await;
            if page
                .update(cx, |page, cx| page.show_info(result, cx))
                .is_err()
            {
                tracing::debug!("the artist page closed before the artist details loaded");
            }
        })
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        self.loading = [
            Self::load(self.id.clone(), Arc::clone(&self.library), cx),
            Self::load_info(self.id.clone(), Arc::clone(&self.library), cx),
        ];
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

    fn show_info(&mut self, result: Result<ArtistInfo, SubsonicError>, cx: &mut Context<Self>) {
        match result {
            Ok(info) => self.info = info,
            Err(error) => tracing::warn!(%error, "could not load the artist's details"),
        }
        cx.notify();
    }

    fn show_top_songs(
        &mut self,
        result: Result<Vec<Track>, SubsonicError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(tracks) => self
                .top_songs
                .update(cx, |table, cx| table.set_tracks(tracks, cx)),
            Err(error) => tracing::warn!(%error, "could not load the artist's top songs"),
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

    fn toggle_favorite(&self, cx: &mut Context<Self>) {
        let ArtistState::Ready(detail) = &self.state else {
            return;
        };
        let (target, favorite) = (
            StarTarget::Artist(detail.artist.id.clone()),
            !detail.artist.favorite,
        );
        self.annotations
            .update(cx, |sync, cx| sync.set(target, favorite, cx));
    }

    fn apply_favorite(&mut self, change: &FavoriteChanged, cx: &mut Context<Self>) {
        let ArtistState::Ready(detail) = &mut self.state else {
            return;
        };
        if change.target != StarTarget::Artist(detail.artist.id.clone()) {
            return;
        }
        detail.artist.favorite = change.favorite;
        cx.notify();
    }

    fn render_actions(&self, detail: &ArtistDetail, cx: &Context<Self>) -> impl IntoElement {
        div()
            .pt(px(ACTIONS_TOP))
            .flex()
            .items_center()
            .gap(px(ACTIONS_GAP))
            .child(
                Button::new(ARTIST_HEART_ID)
                    .outline()
                    .icon(Icon::empty().path(heart_icon(detail.artist.favorite).path()))
                    .on_click(cx.listener(|page, _, _, cx| page.toggle_favorite(cx))),
            )
            .children(self.render_mix_button(cx))
    }

    fn render_mix_button(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let (mix, artist) = (self.mix.clone()?, self.id.clone());
        Some(render_header_button(
            START_MIX_ID,
            IconName::Shuffle,
            START_MIX_LABEL,
            move |_, _, cx| {
                let seed = MixSeed::Artist(artist.clone());
                mix.update(cx, |mix, cx| mix.start(seed, cx));
            },
            cx,
        ))
    }

    fn render_header(&self, detail: &ArtistDetail, cx: &mut Context<Self>) -> AnyElement {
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
                    .gap(px(HEADER_TEXT_GAP))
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
                    .child(self.render_actions(detail, cx)),
            )
            .into_any_element()
    }

    fn render_detail(
        &self,
        detail: &ArtistDetail,
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sections = self
            .sections(detail, cx)
            .into_iter()
            .map(|section| self.render_artist_section(section, detail, width, cx))
            .collect::<Vec<_>>();

        div()
            .flex()
            .flex_col()
            .child(self.render_header(detail, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(SECTION_GAP))
                    .children(sections),
            )
            .into_any_element()
    }
}

impl Render for ArtistPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = tile_width(window);
        let body = match &self.state {
            ArtistState::Loading => Self::render_status(LOADING_LABEL, cx),
            ArtistState::Failed => Self::render_status(FAILED_LABEL, cx),
            ArtistState::Ready(detail) => self.render_detail(detail, width, cx),
        };

        div()
            .id(PAGE_ID)
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .p(px(PAGE_PADDING))
            .pb(px(PAGE_BOTTOM_PADDING))
            .bg(palette(cx).surface)
            .child(body)
    }
}

#[cfg(test)]
mod tests;
