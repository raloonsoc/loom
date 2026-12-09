mod list;
mod sort;

use std::ops::Range;
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AppContext, Context, Entity, EventEmitter, FocusHandle, FontWeight, InteractiveElement,
    IntoElement, MouseButton, MouseDownEvent, ObjectFit, ParentElement, Pixels, Render,
    SharedString, StatefulInteractiveElement, Styled, StyledImage, Subscription, Task,
    TestSupportExt, UniformListScrollHandle, Window, div, img, px, svg, uniform_list,
};
use loom_domain::{Album, AlbumId, AlbumLayout, AlbumSort, CoverArtId, PlaybackState, Settings};
use loom_subsonic::{AlbumListType, MAX_PAGE_SIZE, Page, SubsonicError};

use list::LIST_ROWS_ID;
#[cfg(test)]
pub(super) use list::album_row_id;
pub(super) use sort::AlbumSortChanged;
use sort::SortMenu;

use super::action_menu::{ActionMenu, MenuTarget};
use super::album_filter::AlbumFilter;
use super::album_tile::OpenArtist;
use super::cover_cache::CoverCache;
use super::header_button::render_header_button;
use super::hover_ease::HoverEase;
use super::instant_mix::{InstantMix, MixSeed};
use super::player_bar::{NowPlaying, NowPlayingChanged, PlayerBar};
use super::playing_mark::render_playing_mark;
use super::sidebar::SIDEBAR_WIDTH;
use crate::assets::IconName;
use crate::music_library::MusicLibrary;
use crate::theme::palette;

const LIST_ID: &str = "album-grid";
const TITLE: &str = "Albums";
const LOADING_LABEL: &str = "Loading albums…";
const FAILED_LABEL: &str = "Couldn't load the albums from the server.";
const ALBUM_COUNT_SUFFIX: &str = "albums";
pub(super) const SHUFFLE_LIBRARY_ID: &str = "shuffle-library";
const SHUFFLE_LIBRARY_LABEL: &str = "Shuffle library";
const HEADER_ACTIONS_GAP: f32 = 8.0;

const CARD_ID_PREFIX: &str = "album-card";
const CARD_ARTIST_PREFIX: &str = "album-card-artist";
const PAGE_PADDING: f32 = 40.0;
const HEADER_GAP: f32 = 4.0;
const HEADER_BOTTOM: f32 = 24.0;
const TITLE_SIZE: f32 = 32.0;
const SUBTITLE_SIZE: f32 = 14.0;
const MIN_CARD_WIDTH: f32 = 160.0;
const MAX_COLUMNS: u16 = 24;
pub(super) const COLUMN_GAP: f32 = 20.0;
pub(super) const ROW_GAP: f32 = 24.0;
const CARD_TEXT_GAP: f32 = 2.0;
const COVER_TEXT_GAP: f32 = 8.0;
const COVER_RADIUS: f32 = 8.0;
const CARD_PADDING: f32 = 6.0;
const CARD_BORDER: f32 = 1.0;
const CARD_RADIUS: f32 = 12.0;
const PLACEHOLDER_ICON_SIZE: f32 = 32.0;
const NAME_SIZE: f32 = 14.0;
const ARTIST_SIZE: f32 = 13.0;
pub(super) const NOW_PLAYING_TOGGLE_ID: &str = "album-card-toggle";
const TOGGLE_INSET: f32 = 10.0;
const TOGGLE_SIZE: f32 = 28.0;
const TOGGLE_ICON_SIZE: f32 = 11.0;
const PLAYING_MARK_GAP: f32 = 6.0;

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

    fn render_rows(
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

        let cover_size = card_width - px(2.0 * (CARD_PADDING + CARD_BORDER));
        let artwork = match cover {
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
        };
        let cover = div()
            .size(cover_size)
            .mb(px(COVER_TEXT_GAP))
            .flex()
            .items_center()
            .justify_center()
            .relative()
            .rounded(px(COVER_RADIUS))
            .overflow_hidden()
            .bg(palette(cx).icon_surface)
            .child(artwork)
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
            .w(card_width)
            .p(px(CARD_PADDING))
            .rounded(px(CARD_RADIUS))
            .flex()
            .flex_col()
            .gap(px(CARD_TEXT_GAP))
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

        let colors = palette(cx);
        HoverEase::card(card_id(index), card, colors.text, colors.glass_edge).into_any_element()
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

    fn render_header(&self, cx: &Context<Self>) -> impl IntoElement {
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
mod tests {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, Entity, ScrollStrategy, TestAppContext};

    use super::*;
    use crate::app_shell::library::LibraryContent;
    use crate::app_shell::test_support::{FakeConnector, FakeLibrary, open_shell, saved_server};
    use crate::app_shell::{AppShell, Screen};

    const PAGED_ALBUM_COUNT: usize = 1_200;
    const LARGE_LIBRARY: usize = 20_000;
    const SCROLL_STOPS: [usize; 5] = [0, 1_000, 2_500, 1_000, 0];
    const BENCHMARK_STEP_ROWS: usize = 7;
    const FRAME_BUDGET: Duration = Duration::from_micros(16_667);
    const P95_NUMERATOR: usize = 95;
    const PERCENT: usize = 100;

    fn open_library(
        cx: &mut TestAppContext,
        album_count: usize,
    ) -> Option<(AnyWindowHandle, Arc<FakeConnector>, Entity<AlbumGrid>)> {
        let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_albums(
            album_count,
        )));
        let server = saved_server().ok()?;
        let (window, shell) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
        cx.run_until_parked();
        let grid = album_grid(&shell, cx)?;

        Some((window, connector, grid))
    }

    fn album_grid(shell: &Entity<AppShell>, cx: &TestAppContext) -> Option<Entity<AlbumGrid>> {
        cx.read(|cx| match &shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => Some(browser.grid.clone()),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }

    fn show_row(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        grid: &Entity<AlbumGrid>,
        row: usize,
    ) -> Option<Duration> {
        cx.read(|cx| {
            grid.read(cx)
                .scroll
                .scroll_to_item(row, ScrollStrategy::Top);
        });
        let started = Instant::now();
        cx.update_window(window, |_, window, cx| window.render_frame(cx))
            .ok()?;
        let elapsed = started.elapsed();
        cx.run_until_parked();

        Some(elapsed)
    }

    #[gpui::test]
    fn loads_every_album_page_from_the_server(cx: &mut TestAppContext) {
        let opened = open_library(cx, PAGED_ALBUM_COUNT);
        assert!(opened.is_some(), "the library opens with an album grid");
        let Some((_window, _connector, grid)) = opened else {
            return;
        };

        let (count, load) = cx.read(|cx| {
            let grid = grid.read(cx);
            (grid.album_count(), grid.load)
        });

        assert_eq!(count, PAGED_ALBUM_COUNT);
        assert_eq!(load, AlbumLoad::Complete);
    }

    #[gpui::test]
    fn fetches_each_cover_once_per_session(cx: &mut TestAppContext) {
        let opened = open_library(cx, LARGE_LIBRARY);
        assert!(opened.is_some(), "the library opens with an album grid");
        let Some((window, connector, grid)) = opened else {
            return;
        };

        for row in SCROLL_STOPS {
            assert!(show_row(cx, window, &grid, row).is_some());
        }

        let fetches = connector.library.cover_fetches();
        assert!(!fetches.is_empty(), "visible covers are fetched");
        assert!(
            fetches.len() < LARGE_LIBRARY,
            "only visible covers are fetched"
        );
        assert!(
            fetches.values().all(|count| *count == 1),
            "no cover is fetched twice"
        );
    }

    #[gpui::test]
    #[ignore = "frame-time benchmark; run with `cargo test --release -- --ignored`"]
    fn scrolling_twenty_thousand_albums_stays_within_the_frame_budget(cx: &mut TestAppContext) {
        let opened = open_library(cx, LARGE_LIBRARY);
        assert!(opened.is_some(), "the library opens with an album grid");
        let Some((window, _connector, grid)) = opened else {
            return;
        };
        let rows = cx.read(|cx| grid.read(cx).album_count());

        let mut frames: Vec<Duration> = (0..rows)
            .step_by(BENCHMARK_STEP_ROWS)
            .filter_map(|row| show_row(cx, window, &grid, row))
            .collect();
        frames.sort_unstable();
        let p95 = frames
            .get(frames.len() * P95_NUMERATOR / PERCENT)
            .copied()
            .unwrap_or_default();

        assert!(!frames.is_empty(), "frames were measured");
        assert!(
            p95 < FRAME_BUDGET,
            "p95 frame time {p95:?} over {} frames exceeds the {FRAME_BUDGET:?} budget",
            frames.len()
        );
    }
}
