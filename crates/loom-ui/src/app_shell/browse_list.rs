use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, AppContext, Context, ElementId, Entity, EventEmitter, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Task, TestSupportExt,
    UniformListScrollHandle, Window, div, px, uniform_list,
};
use loom_domain::{Decade, Genre};
use loom_subsonic::SubsonicError;

use super::album_filter::{AlbumFilter, OpenAlbumFilter};
use super::album_grid::{AlbumGrid, AlbumLoad};
use super::page_section::render_status;
use crate::music_library::MusicLibrary;
use crate::theme::palette;

const GENRE_ROW_PREFIX: &str = "genre-row";
const DECADE_ROW_PREFIX: &str = "decade-row";
const GENRES_LIST_ID: &str = "genre-list";
const DECADES_LIST_ID: &str = "decade-list";
const GENRES_TITLE: &str = "Genres";
const DECADES_TITLE: &str = "Years";
const GENRES_LOADING: &str = "Loading genres…";
const DECADES_LOADING: &str = "Loading albums…";
const GENRES_FAILED: &str = "Couldn't load the genres from the server.";
const DECADES_FAILED: &str = "Couldn't load the albums from the server.";
const GENRES_EMPTY: &str = "This server has no genres.";
const DECADES_EMPTY: &str = "No album has a release year.";
const GENRE_NOUNS: (&str, &str) = ("genre", "genres");
const DECADE_NOUNS: (&str, &str) = ("decade", "decades");
const ALBUM_NOUNS: (&str, &str) = ("album", "albums");

const PAGE_PADDING: f32 = 40.0;
const HEADER_GAP: f32 = 4.0;
const HEADER_BOTTOM: f32 = 24.0;
const TITLE_SIZE: f32 = 32.0;
const SUBTITLE_SIZE: f32 = 14.0;
const ROW_HEIGHT: f32 = 40.0;
const ROW_PADDING_X: f32 = 12.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_TEXT_SIZE: f32 = 14.0;
const ROW_DETAIL_SIZE: f32 = 13.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BrowseKind {
    Genres,
    Decades,
}

impl BrowseKind {
    const fn row_prefix(self) -> &'static str {
        match self {
            Self::Genres => GENRE_ROW_PREFIX,
            Self::Decades => DECADE_ROW_PREFIX,
        }
    }

    const fn list_id(self) -> &'static str {
        match self {
            Self::Genres => GENRES_LIST_ID,
            Self::Decades => DECADES_LIST_ID,
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Genres => GENRES_TITLE,
            Self::Decades => DECADES_TITLE,
        }
    }

    const fn status(self, state: BrowseState) -> &'static str {
        match (self, state) {
            (Self::Genres, BrowseState::Loading) => GENRES_LOADING,
            (Self::Decades, BrowseState::Loading) => DECADES_LOADING,
            (Self::Genres, BrowseState::Failed) => GENRES_FAILED,
            (Self::Decades, BrowseState::Failed) => DECADES_FAILED,
            (Self::Genres, BrowseState::Ready) => GENRES_EMPTY,
            (Self::Decades, BrowseState::Ready) => DECADES_EMPTY,
        }
    }

    const fn nouns(self) -> (&'static str, &'static str) {
        match self {
            Self::Genres => GENRE_NOUNS,
            Self::Decades => DECADE_NOUNS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BrowseState {
    Loading,
    Ready,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct BrowseRow {
    pub(super) filter: AlbumFilter,
    title: SharedString,
    detail: SharedString,
}

impl BrowseRow {
    fn new(filter: AlbumFilter, album_count: Option<usize>) -> Self {
        Self {
            title: filter.title(),
            detail: album_count.map_or_else(SharedString::default, counted(ALBUM_NOUNS)),
            filter,
        }
    }
}

enum BrowseSource {
    Genres(Arc<dyn MusicLibrary>),
    Decades(Entity<AlbumGrid>),
}

pub(super) struct BrowseList {
    kind: BrowseKind,
    source: BrowseSource,
    pub(super) rows: Vec<BrowseRow>,
    pub(super) state: BrowseState,
    seen_revision: Option<u64>,
    scroll: UniformListScrollHandle,
    loading: Task<()>,
    _source_changed: Option<Subscription>,
}

impl EventEmitter<OpenAlbumFilter> for BrowseList {}

pub(super) fn row_id(kind: BrowseKind, index: usize) -> ElementId {
    (kind.row_prefix(), index).into()
}

fn counted(nouns: (&'static str, &'static str)) -> impl Fn(usize) -> SharedString {
    move |count| {
        let noun = if count == 1 { nouns.0 } else { nouns.1 };
        format!("{count} {noun}").into()
    }
}

pub(super) fn decade_rows(years: impl Iterator<Item = u16>) -> Vec<BrowseRow> {
    let mut counts = BTreeMap::<Decade, usize>::new();
    for year in years {
        *counts.entry(Decade::containing(year)).or_default() += 1;
    }
    counts
        .into_iter()
        .rev()
        .map(|(decade, count)| BrowseRow::new(AlbumFilter::Decade(decade), Some(count)))
        .collect()
}

fn genre_rows(genres: Vec<Genre>) -> Vec<BrowseRow> {
    genres
        .into_iter()
        .map(|genre| {
            let count = genre
                .album_count
                .and_then(|count| usize::try_from(count).ok());
            BrowseRow::new(AlbumFilter::Genre(genre.name), count)
        })
        .collect()
}

impl BrowseList {
    pub(super) fn genres(library: Arc<dyn MusicLibrary>, cx: &mut Context<Self>) -> Self {
        let loading = Self::load_genres(Arc::clone(&library), cx);
        Self {
            kind: BrowseKind::Genres,
            source: BrowseSource::Genres(library),
            rows: Vec::new(),
            state: BrowseState::Loading,
            seen_revision: None,
            scroll: UniformListScrollHandle::new(),
            loading,
            _source_changed: None,
        }
    }

    pub(super) fn decades(grid: Entity<AlbumGrid>, cx: &mut Context<Self>) -> Self {
        let source_changed = cx.observe(&grid, |list, _, cx| list.follow_grid(cx));
        let mut list = Self {
            kind: BrowseKind::Decades,
            source: BrowseSource::Decades(grid),
            rows: Vec::new(),
            state: BrowseState::Loading,
            seen_revision: None,
            scroll: UniformListScrollHandle::new(),
            loading: Task::ready(()),
            _source_changed: Some(source_changed),
        };
        list.follow_grid(cx);
        list
    }

    fn load_genres(library: Arc<dyn MusicLibrary>, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |list, cx| {
            let result = cx.background_spawn(async move { library.genres() }).await;
            if list
                .update(cx, |list, cx| list.show_genres(result, cx))
                .is_err()
            {
                tracing::debug!("the genre list closed before the genres loaded");
            }
        })
    }

    fn show_genres(&mut self, result: Result<Vec<Genre>, SubsonicError>, cx: &mut Context<Self>) {
        match result {
            Ok(genres) => {
                self.rows = genre_rows(genres);
                self.state = BrowseState::Ready;
            }
            Err(error) => {
                tracing::warn!(%error, "could not load the genres");
                if self.state != BrowseState::Ready {
                    self.state = BrowseState::Failed;
                }
            }
        }
        cx.notify();
    }

    fn follow_grid(&mut self, cx: &mut Context<Self>) {
        let BrowseSource::Decades(grid) = &self.source else {
            return;
        };
        let grid = grid.read(cx);
        let state = match grid.load {
            AlbumLoad::Loading => BrowseState::Loading,
            AlbumLoad::Complete => BrowseState::Ready,
            AlbumLoad::Failed => BrowseState::Failed,
        };
        if self.seen_revision == Some(grid.revision) && self.state == state {
            return;
        }
        if self.seen_revision != Some(grid.revision) {
            self.rows = decade_rows(grid.album_years());
            self.seen_revision = Some(grid.revision);
        }
        self.state = state;
        cx.notify();
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        if let BrowseSource::Genres(library) = &self.source {
            self.loading = Self::load_genres(Arc::clone(library), cx);
        }
    }

    pub(super) fn status(&self) -> Option<&'static str> {
        match (self.state, self.rows.is_empty()) {
            (BrowseState::Loading | BrowseState::Ready, false) => None,
            (state, _) => Some(self.kind.status(state)),
        }
    }

    fn render_rows(&self, range: Range<usize>, cx: &Context<Self>) -> Vec<AnyElement> {
        range
            .filter_map(|index| Some((index, self.rows.get(index)?)))
            .map(|(index, row)| {
                let filter = row.filter.clone();
                div()
                    .id(row_id(self.kind, index))
                    .test_support()
                    .h(px(ROW_HEIGHT))
                    .px(px(ROW_PADDING_X))
                    .flex()
                    .items_center()
                    .justify_between()
                    .rounded(px(ROW_RADIUS))
                    .cursor_pointer()
                    .hover(|row| row.bg(palette(cx).hover_background))
                    .on_click(
                        cx.listener(move |_, _, _, cx| cx.emit(OpenAlbumFilter(filter.clone()))),
                    )
                    .child(
                        div()
                            .text_size(px(ROW_TEXT_SIZE))
                            .truncate()
                            .child(row.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(ROW_DETAIL_SIZE))
                            .text_color(palette(cx).muted_text)
                            .child(row.detail.clone()),
                    )
                    .into_any_element()
            })
            .collect()
    }

    fn render_header(&self, cx: &Context<Self>) -> impl IntoElement {
        let subtitle = match self.status() {
            Some(_) => SharedString::default(),
            None => counted(self.kind.nouns())(self.rows.len()),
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
                    .child(self.kind.title()),
            )
            .child(
                div()
                    .text_size(px(SUBTITLE_SIZE))
                    .text_color(palette(cx).muted_text)
                    .child(subtitle),
            )
    }
}

impl Render for BrowseList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.status() {
            Some(message) => render_status(message, cx),
            None => uniform_list(
                self.kind.list_id(),
                self.rows.len(),
                cx.processor(|list, range, _window, cx| list.render_rows(range, cx)),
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
