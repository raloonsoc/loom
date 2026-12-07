use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Context, ElementId, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, div, px,
};
use std::time::Duration;

use loom_cache::LyricsMatch;
use loom_domain::{CoverArtId, MatchField, Ranked};

use super::CommandPalette;
use super::entries::{Entry, Found};
use crate::app_shell::album_detail::format_duration;
use crate::app_shell::album_tile::{TileShape, render_cover};
use crate::app_shell::cover_cache::CoverCache;
use crate::assets::IconName;
use crate::theme::palette;

pub(in crate::app_shell) const SONG_ROW_PREFIX: &str = "palette-song";
pub(in crate::app_shell) const ALBUM_ROW_PREFIX: &str = "palette-album";
pub(in crate::app_shell) const ARTIST_ROW_PREFIX: &str = "palette-artist";
pub(in crate::app_shell) const TOP_RESULT_ID: &str = "palette-top-result";
pub(in crate::app_shell) const LYRICS_ROW_PREFIX: &str = "palette-lyrics";
const LYRICS_TAG: &str = "LYRICS";
const LINE_NOUN: (&str, &str) = ("matching line", "matching lines");

const SONG_KIND: &str = "Song";
const ALBUM_KIND: &str = "Album";
const ARTIST_KIND: &str = "Artist";
const KIND_SEPARATOR: &str = " · ";
const PLAY_HINT: &str = "PLAY ↵";
const OPEN_HINT: &str = "OPEN ↵";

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

pub(super) struct Row {
    id: ElementId,
    title: SharedString,
    subtitle: SharedString,
    tag: Option<&'static str>,
    hint: &'static str,
    cover: Option<CoverArtId>,
    placeholder: IconName,
    shape: TileShape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RowPlace {
    pub(super) entry: Entry,
    pub(super) top: bool,
    pub(super) selected: bool,
}

const fn match_label(field: MatchField) -> &'static str {
    match field {
        MatchField::Title => "TITLE",
        MatchField::Version => "VERSION",
        MatchField::Artist => "ARTIST",
        MatchField::Album => "ALBUM",
    }
}

fn subtitle(kind: &'static str, credit: Option<&str>) -> SharedString {
    match credit {
        Some(credit) if !credit.is_empty() => format!("{kind}{KIND_SEPARATOR}{credit}").into(),
        Some(_) | None => SharedString::new_static(kind),
    }
}

fn lyrics_subtitle(lines: usize, first: Option<Duration>) -> SharedString {
    let noun = if lines == 1 { LINE_NOUN.0 } else { LINE_NOUN.1 };
    match first {
        Some(first) => format!("{lines} {noun}{KIND_SEPARATOR}{}", format_duration(first)).into(),
        None => format!("{lines} {noun}").into(),
    }
}

fn row_id(entry: Entry, top: bool) -> ElementId {
    match (top, entry) {
        (true, _) => TOP_RESULT_ID.into(),
        (false, Entry::Lyrics(index)) => (LYRICS_ROW_PREFIX, index).into(),
        (false, Entry::Song(index)) => (SONG_ROW_PREFIX, index).into(),
        (false, Entry::Album(index)) => (ALBUM_ROW_PREFIX, index).into(),
        (false, Entry::Artist(index)) => (ARTIST_ROW_PREFIX, index).into(),
    }
}

pub(super) fn row(found: &Found, entry: Entry, top: bool) -> Option<Row> {
    let id = row_id(entry, top);
    let ranked = &found.ranked;
    Some(match entry {
        Entry::Song(index) => {
            let Ranked { item, matched, .. } = ranked.tracks.get(index)?;
            Row {
                id,
                title: item.title.clone().into(),
                subtitle: subtitle(SONG_KIND, item.artists.display.as_deref()),
                tag: matched.map(match_label),
                hint: PLAY_HINT,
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
                hint: OPEN_HINT,
                cover: item.cover_art.clone(),
                placeholder: IconName::Album,
                shape: TileShape::Square,
            }
        }
        Entry::Lyrics(index) => {
            let LyricsMatch {
                track,
                lines,
                first,
            } = found.lyrics.get(index)?;
            Row {
                id,
                title: track.title.clone().into(),
                subtitle: lyrics_subtitle(*lines, *first),
                tag: Some(LYRICS_TAG),
                hint: PLAY_HINT,
                cover: track.cover_art.clone(),
                placeholder: IconName::MusicNote,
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
                hint: OPEN_HINT,
                cover: item.cover_art.clone(),
                placeholder: IconName::Artist,
                shape: TileShape::Round,
            }
        }
    })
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

fn render_hint(hint: &'static str, cx: &App) -> AnyElement {
    div()
        .flex_none()
        .text_size(px(TAG_SIZE))
        .text_color(palette(cx).accent)
        .child(hint)
        .into_any_element()
}

impl CommandPalette {
    pub(super) fn render_row(
        &self,
        row: Row,
        place: RowPlace,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let RowPlace {
            entry,
            top,
            selected,
        } = place;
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
            .flex_none()
            .h(px(height))
            .px(px(ROW_PADDING_X))
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .rounded(px(ROW_RADIUS))
            .cursor_pointer()
            .when_else(
                selected,
                |row| row.bg(palette(cx).selected_background),
                |row| row.hover(|row| row.bg(palette(cx).hover_background)),
            )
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
            .when(selected, |element| element.child(render_hint(row.hint, cx)))
            .into_any_element()
    }
}
