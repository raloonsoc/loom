use gpui_kit::component::input::Input;
use gpui_kit::{
    AnyElement, App, Context, ElementId, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, deferred, div, px,
    svg,
};
use loom_domain::{CoverArtId, MatchField, Ranked, RankedResults, ResultKind};

use super::entries::{Entry, Filter, entries};
use super::{CommandPalette, Results};
use crate::app_shell::album_tile::{TileShape, render_cover};
use crate::app_shell::cover_cache::CoverCache;
use crate::app_shell::glass::glass_surface;
use crate::assets::IconName;
use crate::keymap::{
    COMMAND_PALETTE_CONTEXT, CloseCommandPalette, NextPaletteFilter, PreviousPaletteFilter,
};
use crate::theme::palette;

pub(in crate::app_shell) const PALETTE_ID: &str = "command-palette";
pub(in crate::app_shell) const INPUT_ID: &str = "command-palette-input";
pub(in crate::app_shell) const SONG_ROW_PREFIX: &str = "palette-song";
pub(in crate::app_shell) const ALBUM_ROW_PREFIX: &str = "palette-album";
pub(in crate::app_shell) const ARTIST_ROW_PREFIX: &str = "palette-artist";
pub(in crate::app_shell) const TOP_RESULT_ID: &str = "palette-top-result";
const RESULTS_ID: &str = "command-palette-results";
const INPUT_LABEL: &str = "Search music";

const HINT: &str = "Find songs, albums, and artists on your server.";
const SEARCHING_LABEL: &str = "Searching…";
const FAILED_LABEL: &str = "Couldn't search the server.";
const NO_RESULTS_PREFIX: &str = "No results for";
const TOP_RESULT_HEADING: &str = "Top result";
const SONGS_HEADING: &str = "Songs";
const ALBUMS_HEADING: &str = "Albums";
const ARTISTS_HEADING: &str = "Artists";
const SONG_KIND: &str = "Song";
const ALBUM_KIND: &str = "Album";
const ARTIST_KIND: &str = "Artist";
const KIND_SEPARATOR: &str = " · ";

const PALETTE_PRIORITY: usize = 2;
const PALETTE_WIDTH: f32 = 640.0;
const PALETTE_TOP: f32 = 96.0;
const PALETTE_RADIUS: f32 = 16.0;
const PALETTE_PADDING: f32 = 8.0;
const RESULTS_MAX_HEIGHT: f32 = 440.0;
const SEARCH_ICON_SIZE: f32 = 16.0;
const STATUS_PADDING: f32 = 16.0;
const STATUS_SIZE: f32 = 13.0;
const HEADING_SIZE: f32 = 11.0;
const HEADING_PADDING_X: f32 = 10.0;
const HEADING_PADDING_TOP: f32 = 10.0;
const HEADING_PADDING_BOTTOM: f32 = 4.0;
const ROW_HEIGHT: f32 = 48.0;
const ROW_PADDING_X: f32 = 10.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_GAP: f32 = 12.0;
const ROW_COVER_SIZE: f32 = 36.0;
const TOP_ROW_HEIGHT: f32 = 68.0;
const TOP_COVER_SIZE: f32 = 52.0;
const TAG_PADDING_X: f32 = 6.0;
const TAG_RADIUS: f32 = 4.0;
const TAG_SIZE: f32 = 10.0;
const TITLE_SIZE: f32 = 14.0;
const SUBTITLE_SIZE: f32 = 12.0;

struct Row {
    id: ElementId,
    title: SharedString,
    subtitle: SharedString,
    tag: Option<&'static str>,
    cover: Option<CoverArtId>,
    placeholder: IconName,
    shape: TileShape,
}

const fn match_label(field: MatchField) -> &'static str {
    match field {
        MatchField::Title => "TITLE",
        MatchField::Version => "VERSION",
        MatchField::Artist => "ARTIST",
        MatchField::Album => "ALBUM",
    }
}

const fn section_heading(kind: ResultKind) -> &'static str {
    match kind {
        ResultKind::Song => SONGS_HEADING,
        ResultKind::Album => ALBUMS_HEADING,
        ResultKind::Artist => ARTISTS_HEADING,
    }
}

fn subtitle(kind: &'static str, credit: Option<&str>) -> SharedString {
    match credit {
        Some(credit) if !credit.is_empty() => format!("{kind}{KIND_SEPARATOR}{credit}").into(),
        Some(_) | None => SharedString::new_static(kind),
    }
}

fn row_id(entry: Entry, top: bool) -> ElementId {
    match (top, entry) {
        (true, _) => TOP_RESULT_ID.into(),
        (false, Entry::Song(index)) => (SONG_ROW_PREFIX, index).into(),
        (false, Entry::Album(index)) => (ALBUM_ROW_PREFIX, index).into(),
        (false, Entry::Artist(index)) => (ARTIST_ROW_PREFIX, index).into(),
    }
}

fn row(ranked: &RankedResults, entry: Entry, top: bool) -> Option<Row> {
    let id = row_id(entry, top);
    Some(match entry {
        Entry::Song(index) => {
            let Ranked { item, matched, .. } = ranked.tracks.get(index)?;
            Row {
                id,
                title: item.title.clone().into(),
                subtitle: subtitle(SONG_KIND, item.artists.display.as_deref()),
                tag: matched.map(match_label),
                cover: item.cover_art.clone(),
                placeholder: IconName::MusicNote,
                shape: TileShape::Square,
            }
        }
        Entry::Album(index) => {
            let Ranked { item, matched, .. } = ranked.albums.get(index)?;
            Row {
                id,
                title: item.name.clone().into(),
                subtitle: subtitle(ALBUM_KIND, item.artists.display.as_deref()),
                tag: matched.map(match_label),
                cover: item.cover_art.clone(),
                placeholder: IconName::Album,
                shape: TileShape::Square,
            }
        }
        Entry::Artist(index) => {
            let Ranked { item, matched, .. } = ranked.artists.get(index)?;
            Row {
                id,
                title: item.name.clone().into(),
                subtitle: subtitle(ARTIST_KIND, None),
                tag: matched.map(match_label),
                cover: item.cover_art.clone(),
                placeholder: IconName::Artist,
                shape: TileShape::Round,
            }
        }
    })
}

fn render_status(message: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .p(px(STATUS_PADDING))
        .text_size(px(STATUS_SIZE))
        .text_color(palette(cx).muted_text)
        .child(message.into())
        .into_any_element()
}

fn render_heading(heading: &'static str, cx: &App) -> AnyElement {
    div()
        .px(px(HEADING_PADDING_X))
        .pt(px(HEADING_PADDING_TOP))
        .pb(px(HEADING_PADDING_BOTTOM))
        .text_size(px(HEADING_SIZE))
        .text_color(palette(cx).muted_text)
        .child(heading.to_uppercase())
        .into_any_element()
}

fn render_tag(tag: &'static str, cx: &App) -> AnyElement {
    div()
        .flex_none()
        .px(px(TAG_PADDING_X))
        .rounded(px(TAG_RADIUS))
        .border_1()
        .border_color(palette(cx).border)
        .text_size(px(TAG_SIZE))
        .text_color(palette(cx).muted_text)
        .child(tag)
        .into_any_element()
}

impl CommandPalette {
    fn render_row(&self, row: Row, entry: Entry, top: bool, cx: &mut Context<Self>) -> AnyElement {
        let cover = row.cover.as_ref().and_then(|id| {
            self.services
                .covers
                .update(cx, |covers: &mut CoverCache, cx| covers.cover(id, cx))
        });
        let (height, cover_size) = if top {
            (TOP_ROW_HEIGHT, TOP_COVER_SIZE)
        } else {
            (ROW_HEIGHT, ROW_COVER_SIZE)
        };
        div()
            .id(row.id)
            .test_support()
            .h(px(height))
            .px(px(ROW_PADDING_X))
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .rounded(px(ROW_RADIUS))
            .cursor_pointer()
            .hover(|row| row.bg(palette(cx).hover_background))
            .on_click(
                cx.listener(move |palette, _, window, cx| palette.activate(entry, window, cx)),
            )
            .child(render_cover(
                cover,
                row.placeholder,
                px(cover_size),
                row.shape,
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(div().text_size(px(TITLE_SIZE)).truncate().child(row.title))
                    .child(
                        div()
                            .text_size(px(SUBTITLE_SIZE))
                            .text_color(palette(cx).muted_text)
                            .truncate()
                            .child(row.subtitle),
                    ),
            )
            .children(row.tag.map(|tag| render_tag(tag, cx)))
            .into_any_element()
    }

    fn render_results(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (query, ranked) = match &self.results {
            Results::Idle => return vec![render_status(HINT, cx)],
            Results::Searching => return vec![render_status(SEARCHING_LABEL, cx)],
            Results::Failed => return vec![render_status(FAILED_LABEL, cx)],
            Results::Ready { query, ranked } => (query, ranked),
        };
        if ranked.is_empty() {
            return vec![render_status(format!("{NO_RESULTS_PREFIX} “{query}”."), cx)];
        }
        let mut elements = Vec::new();
        let mut section = None;
        for (position, entry) in entries(ranked, self.filter).into_iter().enumerate() {
            let top = position == 0 && self.filter == Filter::All && ranked.top.is_some();
            if top {
                elements.push(render_heading(TOP_RESULT_HEADING, cx));
            } else if section != Some(entry.kind()) {
                section = Some(entry.kind());
                elements.push(render_heading(section_heading(entry.kind()), cx));
            }
            if let Some(row) = row(ranked, entry, top) {
                elements.push(self.render_row(row, entry, top, cx));
            }
        }
        elements
    }
}

impl Render for CommandPalette {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        let panel = glass_surface(
            div()
                .id(PALETTE_ID)
                .test_support()
                .key_context(COMMAND_PALETTE_CONTEXT)
                .occlude()
                .w(px(PALETTE_WIDTH))
                .p(px(PALETTE_PADDING))
                .flex()
                .flex_col()
                .text_color(palette(cx).text)
                .on_mouse_down_out(cx.listener(|palette, _, window, cx| palette.close(window, cx)))
                .on_action(cx.listener(|palette, _: &CloseCommandPalette, window, cx| {
                    palette.close(window, cx);
                }))
                .on_action(cx.listener(|palette, _: &NextPaletteFilter, _, cx| {
                    palette.set_filter(palette.filter.next(), cx);
                }))
                .on_action(cx.listener(|palette, _: &PreviousPaletteFilter, _, cx| {
                    palette.set_filter(palette.filter.previous(), cx);
                })),
            PALETTE_RADIUS,
            cx,
        )
        .child(
            Input::new(&self.input)
                .id(INPUT_ID)
                .aria_label(INPUT_LABEL)
                .appearance(false)
                .prefix(
                    svg()
                        .path(IconName::Search.path())
                        .size(px(SEARCH_ICON_SIZE))
                        .text_color(palette(cx).muted_text),
                ),
        )
        .child(self.render_chips(cx))
        .child(
            div()
                .id(RESULTS_ID)
                .max_h(px(RESULTS_MAX_HEIGHT))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .children(self.render_results(cx)),
        );
        deferred(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .justify_center()
                .pt(px(PALETTE_TOP))
                .child(panel),
        )
        .with_priority(PALETTE_PRIORITY)
        .into_any_element()
    }
}
