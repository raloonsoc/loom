mod cards;
mod list;
mod sort;

use std::sync::Arc;

use gpui_kit::{
    AppContext, Context, Entity, EventEmitter, FocusHandle, IntoElement, ParentElement, Pixels,
    Render, SharedString, Styled, Subscription, Task, UniformListScrollHandle, Window, div, px,
    uniform_list,
};
use loom_domain::{Album, AlbumId, AlbumLayout, AlbumSort, CoverArtId, Settings};
use loom_subsonic::{AlbumListType, MAX_PAGE_SIZE, Page, SubsonicError};

use list::LIST_ROWS_ID;
#[cfg(test)]
pub(super) use list::album_row_id;
pub(super) use sort::AlbumSortChanged;
use sort::SortMenu;

use super::action_menu::ActionMenu;
use super::album_filter::AlbumFilter;
use super::album_tile::OpenArtist;
use super::cover_cache::CoverCache;
use super::instant_mix::InstantMix;
use super::player_bar::{NowPlaying, NowPlayingChanged, PlayerBar};
use super::sidebar::SIDEBAR_WIDTH;
use crate::music_library::MusicLibrary;
use crate::theme::palette;

const LIST_ID: &str = "album-grid";
const ALBUM_COUNT_SUFFIX: &str = "albums";
pub(super) const SHUFFLE_LIBRARY_ID: &str = "shuffle-library";

const CARD_ID_PREFIX: &str = "album-card";
const CARD_ARTIST_PREFIX: &str = "album-card-artist";
const PAGE_PADDING: f32 = 40.0;
const MIN_CARD_WIDTH: f32 = 160.0;
const MAX_COLUMNS: u16 = 24;
pub(super) const COLUMN_GAP: f32 = 20.0;
pub(super) const ROW_GAP: f32 = 24.0;
pub(super) const NOW_PLAYING_TOGGLE_ID: &str = "album-card-toggle";

struct AlbumCard {
    album: Album,
    id: AlbumId,
    name: SharedString,
    artist: SharedString,
    cover_art: Option<CoverArtId>,
}

impl From<Album> for AlbumCard {
    fn from(album: Album) -> Self {
        Self {
            id: album.id.clone(),
            name: album.name.clone().into(),
            artist: album.artists.display.clone().unwrap_or_default().into(),
            cover_art: album.cover_art.clone(),
            album,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AlbumLoad {
    Loading,
    Complete,
    Failed,
}

pub(super) struct OpenAlbum(pub(super) AlbumId);

pub(super) struct AlbumGrid {
    cards: Vec<AlbumCard>,
    count_label: SharedString,
    pub(super) load: AlbumLoad,
    library: Arc<dyn MusicLibrary>,
    covers: Entity<CoverCache>,
    pub(super) scroll: UniformListScrollHandle,
    player: Option<Entity<PlayerBar>>,
    menu: Entity<ActionMenu>,
    mix: Option<Entity<InstantMix>>,
    now_playing: Option<NowPlaying>,
    sort: AlbumSort,
    filter: Option<AlbumFilter>,
    pub(super) revision: u64,
    pub(super) layout: AlbumLayout,
    sort_menu: Option<SortMenu>,
    sort_focus: FocusHandle,
    loading: Task<()>,
    _covers_changed: Subscription,
    _now_playing_changed: Option<Subscription>,
}

impl EventEmitter<OpenAlbum> for AlbumGrid {}
impl EventEmitter<AlbumSortChanged> for AlbumGrid {}
impl EventEmitter<OpenArtist> for AlbumGrid {}

pub(super) fn card_id(index: usize) -> (&'static str, usize) {
    (CARD_ID_PREFIX, index)
}

pub(super) fn card_artist_id(index: usize) -> (&'static str, usize) {
    (CARD_ARTIST_PREFIX, index)
}

pub(super) fn grid_layout(window: &Window, min_card_width: f32) -> (u16, Pixels) {
    let available = f32::from(window.viewport_size().width) - SIDEBAR_WIDTH - 2.0 * PAGE_PADDING;
    let row_width = |columns: u16| {
        f32::from(columns) * min_card_width + f32::from(columns.saturating_sub(1)) * COLUMN_GAP
    };
    let columns = (1..=MAX_COLUMNS)
        .rev()
        .find(|columns| row_width(*columns) <= available)
        .unwrap_or(1);
    let gaps = f32::from(columns - 1) * COLUMN_GAP;
    let card_width = ((available - gaps) / f32::from(columns)).max(min_card_width);

    (columns, px(card_width))
}

impl AlbumGrid {
    pub(super) fn new(
        library: Arc<dyn MusicLibrary>,
        covers: Entity<CoverCache>,
        player: Option<Entity<PlayerBar>>,
        menu: Entity<ActionMenu>,
        settings: Settings,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::listing(None, library, covers, player, menu, settings, cx)
    }

    pub(super) fn filtered(
        filter: AlbumFilter,
        library: Arc<dyn MusicLibrary>,
        covers: Entity<CoverCache>,
        player: Option<Entity<PlayerBar>>,
        menu: Entity<ActionMenu>,
        settings: Settings,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::listing(Some(filter), library, covers, player, menu, settings, cx)
    }

    fn listing(
        filter: Option<AlbumFilter>,
        library: Arc<dyn MusicLibrary>,
        covers: Entity<CoverCache>,
        player: Option<Entity<PlayerBar>>,
        menu: Entity<ActionMenu>,
        settings: Settings,
        cx: &mut Context<Self>,
    ) -> Self {
        let sort = settings.album_sort;
        let list = filter
            .as_ref()
            .map_or_else(|| AlbumListType::from(sort), AlbumListType::from);
        let loading = Self::load_albums(Arc::clone(&library), list, cx);
        let covers_changed = cx.observe(&covers, |_, _, cx| cx.notify());
        let now_playing_changed = player.as_ref().map(|player| {
            cx.subscribe(player, |grid, _, NowPlayingChanged(now), cx| {
                grid.now_playing.clone_from(now);
                cx.notify();
            })
        });

        Self {
            cards: Vec::new(),
            count_label: SharedString::default(),
            load: AlbumLoad::Loading,
            library,
            covers,
            scroll: UniformListScrollHandle::new(),
            player,
            menu,
            mix: None,
            now_playing: None,
            sort,
            filter,
            revision: 0,
            layout: settings.album_layout,
            sort_menu: None,
            sort_focus: cx.focus_handle(),
            loading,
            _covers_changed: covers_changed,
            _now_playing_changed: now_playing_changed,
        }
    }

    #[must_use]
    pub(super) fn with_mix(mut self, mix: Entity<InstantMix>) -> Self {
        self.mix = Some(mix);
        self
    }

    #[cfg(test)]
    pub(super) fn shown_sort(&self) -> AlbumSort {
        self.sort
    }

    #[cfg(test)]
    pub(super) fn album_count(&self) -> usize {
        self.cards.len()
    }

    #[cfg(test)]
    pub(super) fn albums(&self) -> impl Iterator<Item = &Album> {
        self.cards.iter().map(|card| &card.album)
    }

    pub(super) fn album_years(&self) -> impl Iterator<Item = u16> + '_ {
        self.cards.iter().filter_map(|card| card.album.year)
    }

    pub(super) fn title(&self) -> Option<SharedString> {
        self.filter.as_ref().map(AlbumFilter::title)
    }

    fn list_type(&self) -> AlbumListType {
        self.filter
            .as_ref()
            .map_or_else(|| AlbumListType::from(self.sort), AlbumListType::from)
    }

    fn load_albums(
        library: Arc<dyn MusicLibrary>,
        list: AlbumListType,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        cx.spawn(async move |grid, cx| {
            let mut offset = 0_u32;
            loop {
                let Ok(page) = Page::new(MAX_PAGE_SIZE, offset) else {
                    return;
                };
                let (library, list) = (Arc::clone(&library), list.clone());
                let result = cx
                    .background_spawn(async move {
                        library
                            .albums(&list, page)
                            .map(|albums| albums.into_iter().map(AlbumCard::from).collect())
                    })
                    .await;
                let cards: Vec<AlbumCard> = match result {
                    Ok(cards) => cards,
                    Err(error) => {
                        tracing::warn!(%error, "could not load an album page");
                        if grid
                            .update(cx, |grid, cx| grid.finish_loading(AlbumLoad::Failed, cx))
                            .is_err()
                        {
                            tracing::debug!("the album grid closed before loading finished");
                        }
                        return;
                    }
                };
                let received = cards.len();
                let complete = received < usize::from(MAX_PAGE_SIZE);
                let appended = grid.update(cx, |grid, cx| {
                    grid.append(cards, cx);
                    if complete {
                        grid.finish_loading(AlbumLoad::Complete, cx);
                    }
                });
                if complete || appended.is_err() {
                    return;
                }
                offset = offset.saturating_add(u32::try_from(received).unwrap_or(u32::MAX));
            }
        })
    }

    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.load == AlbumLoad::Loading {
            return;
        }
        let (library, list) = (Arc::clone(&self.library), self.list_type());
        self.loading = cx.spawn(async move |grid, cx| {
            let result = cx
                .background_spawn(async move { all_albums(library.as_ref(), &list) })
                .await;
            let cards = match result {
                Ok(cards) => cards,
                Err(error) => {
                    tracing::warn!(%error, "could not refresh the albums");
                    return;
                }
            };
            if grid.update(cx, |grid, cx| grid.replace(cards, cx)).is_err() {
                tracing::debug!("the album grid closed before the refresh finished");
            }
        });
    }

    fn replace(&mut self, cards: Vec<AlbumCard>, cx: &mut Context<Self>) {
        self.cards = cards;
        self.count_label = format!("{} {ALBUM_COUNT_SUFFIX}", self.cards.len()).into();
        self.revision += 1;
        self.load = AlbumLoad::Complete;
        cx.notify();
    }

    fn append(&mut self, cards: Vec<AlbumCard>, cx: &mut Context<Self>) {
        self.cards.extend(cards);
        self.count_label = format!("{} {ALBUM_COUNT_SUFFIX}", self.cards.len()).into();
        self.revision += 1;
        cx.notify();
    }

    fn finish_loading(&mut self, load: AlbumLoad, cx: &mut Context<Self>) {
        self.load = load;
        cx.notify();
    }

    fn cover(&self, id: &CoverArtId, cx: &mut Context<Self>) -> Option<Arc<gpui_kit::Image>> {
        self.covers.update(cx, |covers, cx| covers.cover(id, cx))
    }
}

fn all_albums(
    library: &dyn MusicLibrary,
    list: &AlbumListType,
) -> Result<Vec<AlbumCard>, SubsonicError> {
    let mut cards = Vec::new();
    loop {
        let offset = u32::try_from(cards.len()).unwrap_or(u32::MAX);
        let Ok(page) = Page::new(MAX_PAGE_SIZE, offset) else {
            return Ok(cards);
        };
        let albums = library.albums(list, page)?;
        let complete = albums.len() < usize::from(MAX_PAGE_SIZE);
        cards.extend(albums.into_iter().map(AlbumCard::from));
        if complete {
            return Ok(cards);
        }
    }
}

impl Render for AlbumGrid {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (columns, card_width) = grid_layout(window, MIN_CARD_WIDTH);
        let columns = usize::from(columns);
        let rows = self.cards.len().div_ceil(columns);
        let body = match self.layout {
            AlbumLayout::Grid => uniform_list(
                LIST_ID,
                rows,
                cx.processor(move |grid, range, _window, cx| {
                    grid.render_rows(range, columns, card_width, cx)
                }),
            ),
            AlbumLayout::List => uniform_list(
                LIST_ROWS_ID,
                self.cards.len(),
                cx.processor(|grid, range, _window, cx| grid.render_list_rows(range, cx)),
            ),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .p(px(PAGE_PADDING))
            .pb_0()
            .bg(palette(cx).surface)
            .child(self.render_header(cx))
            .children(self.render_sort_menu(cx))
            .child(body.track_scroll(&self.scroll).flex_1())
    }
}

#[cfg(test)]
mod tests;
