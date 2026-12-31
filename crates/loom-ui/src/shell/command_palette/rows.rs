use std::collections::HashSet;
use std::time::Duration;

use loom_cache::LyricsMatch;
use loom_domain::{CoverArtId, MatchField, Ranked};
use rune::{Cursor, El, Spring, col, row, text};

use super::entries::{Entry, Filter, Found, entries as listed_entries};
use crate::shell::album_page::format_duration;
use crate::shell::{Browser, Shell};
use crate::theme::{gpui_scaled_text_style, gpui_text_style};
use crate::visual::{hoverable, outline_selected};
use crate::{IconName, Palette, Rgba, TileShape, render_cover};

pub(in crate::shell) const SONG_ROW_PREFIX: &str = "palette-song";
pub(in crate::shell) const ALBUM_ROW_PREFIX: &str = "palette-album";
pub(in crate::shell) const ARTIST_ROW_PREFIX: &str = "palette-artist";
pub(in crate::shell) const TOP_RESULT_ID: &str = "palette-top-result";
pub(in crate::shell) const LYRICS_ROW_PREFIX: &str = "palette-lyrics";
const LYRICS_TAG: &str = "Lyrics";
const LINE_NOUN: (&str, &str) = ("matching line", "matching lines");

const SONG_KIND: &str = "Song";
const ALBUM_KIND: &str = "Album";
const ARTIST_KIND: &str = "Artist";
const KIND_SEPARATOR: &str = " · ";
const PLAY_HINT: &str = "Play ↵";
const OPEN_HINT: &str = "Open ↵";

const ROW_HEIGHT: f32 = 50.0;
const ROW_PADDING_X: f32 = 12.0;
const ROW_RADIUS: f32 = 14.0;
const ROW_GAP: f32 = 12.0;
const ROW_COVER_SIZE: f32 = 38.0;
const ROW_COVER_RADIUS: f32 = 10.0;
const TAG_PADDING_X: f32 = 7.0;
const TAG_RADIUS: f32 = 7.0;
const TAG_SIZE: f32 = 11.0;
const TAG_BORDER: f32 = 1.0;
const TITLE_SIZE: f32 = 14.0;
const TITLE_WEIGHT: f32 = 600.0;
const SUBTITLE_SIZE: f32 = 13.0;
const SUBTITLE_LINE: f32 = 1.31;
const REGULAR_WEIGHT: f32 = 400.0;
const HINT_SIZE: f32 = 12.0;

pub(super) struct Row {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) subtitle: String,
    length: Option<String>,
    pub(super) tag: Option<&'static str>,
    pub(super) hint: &'static str,
    pub(super) cover: Option<CoverArtId>,
    placeholder: IconName,
    pub(super) shape: TileShape,
}

const fn match_label(field: MatchField) -> &'static str {
    match field {
        MatchField::Title => "Title",
        MatchField::Version => "Version",
        MatchField::Artist => "Artist",
        MatchField::Album => "Album",
    }
}

fn subtitle(
    kind: &'static str,
    credit: Option<&str>,
    length: Option<&String>,
    top: bool,
) -> String {
    let credit = credit.filter(|credit| !credit.is_empty());
    if !top {
        return credit.unwrap_or(kind).to_owned();
    }
    std::iter::once(kind)
        .chain(credit)
        .chain(length.map(String::as_str))
        .collect::<Vec<_>>()
        .join(KIND_SEPARATOR)
}

fn lyrics_subtitle(lines: usize, first: Option<Duration>) -> String {
    let noun = if lines == 1 { LINE_NOUN.0 } else { LINE_NOUN.1 };
    match first {
        Some(first) => format!("{lines} {noun}{KIND_SEPARATOR}{}", format_duration(first)),
        None => format!("{lines} {noun}"),
    }
}

pub(super) fn row_key(entry: Entry, top: bool) -> String {
    match (top, entry) {
        (true, _) => TOP_RESULT_ID.to_owned(),
        (false, Entry::Lyrics(index)) => format!("{LYRICS_ROW_PREFIX}-{index}"),
        (false, Entry::Song(index)) => format!("{SONG_ROW_PREFIX}-{index}"),
        (false, Entry::Album(index)) => format!("{ALBUM_ROW_PREFIX}-{index}"),
        (false, Entry::Artist(index)) => format!("{ARTIST_ROW_PREFIX}-{index}"),
    }
}

pub(super) fn covers(found: &Found, filter: Filter) -> HashSet<CoverArtId> {
    listed_entries(found, filter)
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::Song(index) => found
                .ranked
                .tracks
                .get(index)
                .and_then(|ranked| ranked.item.cover_art.clone()),
            Entry::Album(index) => found
                .ranked
                .albums
                .get(index)
                .and_then(|ranked| ranked.item.cover_art.clone()),
            Entry::Artist(index) => found
                .ranked
                .artists
                .get(index)
                .and_then(|ranked| ranked.item.cover_art.clone()),
            Entry::Lyrics(index) => found
                .lyrics
                .get(index)
                .and_then(|found| found.track.cover_art.clone()),
        })
        .collect()
}

pub(super) fn row_for(found: &Found, entry: Entry, top: bool) -> Option<Row> {
    let id = row_key(entry, top);
    let ranked = &found.ranked;
    Some(match entry {
        Entry::Song(index) => {
            let Ranked { item, matched, .. } = ranked.tracks.get(index)?;
            let length = item.duration.map(format_duration);
            let credit = item.artists.display.as_deref();
            Row {
                id,
                title: item.title.clone(),
                subtitle: subtitle(SONG_KIND, credit, length.as_ref(), top),
                length,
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
                title: item.name.clone(),
                subtitle: subtitle(ALBUM_KIND, item.artists.display.as_deref(), None, top),
                length: None,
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
                title: track.title.clone(),
                subtitle: lyrics_subtitle(*lines, *first),
                length: track.duration.map(format_duration),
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
                title: item.name.clone(),
                subtitle: ARTIST_KIND.to_owned(),
                length: None,
                tag: matched.map(match_label),
                hint: OPEN_HINT,
                cover: item.cover_art.clone(),
                placeholder: IconName::Artist,
                shape: TileShape::Round,
            }
        }
    })
}

pub(super) fn render_tag(tag: &'static str, palette: &Palette, scale: f32) -> El {
    row()
        .shrink_by(0.0)
        .px(TAG_PADDING_X)
        .radius(TAG_RADIUS)
        .border_layout()
        .border(TAG_BORDER, palette.border.into())
        .child(
            text(tag)
                .motion(Spring::NONE)
                .font(gpui_text_style(TAG_SIZE, REGULAR_WEIGHT, scale))
                .color(palette.muted_text.into()),
        )
}

fn side_text(content: String, color: Rgba, scale: f32) -> El {
    text(content)
        .shrink_by(0.0)
        .motion(Spring::NONE)
        .font(gpui_text_style(HINT_SIZE, REGULAR_WEIGHT, scale))
        .color(color.into())
}

pub(super) fn cover(browser: &Browser, entry_row: &Row, size: f32, palette: &Palette) -> El {
    let id = entry_row.cover.as_ref();
    let image = id.and_then(|id| browser.covers.image(id));
    let frame = render_cover(image, entry_row.placeholder, size, entry_row.shape, palette);
    let Some(id) = id.cloned() else {
        return frame;
    };
    frame
        .key(format!("{}-{id}", entry_row.id))
        .on_mount(move |shell: &mut Shell, _| {
            if let Some(browser) = shell.browser_mut() {
                browser.covers.cover(&id);
            }
        })
}

pub(super) fn pressable(element: El, entry: Entry) -> El {
    element
        .shrink_by(0.0)
        .items_center()
        .motion(Spring::NONE)
        .cursor(Cursor::Pointer)
        .focusable(false)
        .preserve_focus_on_press(true)
        .on_press(move |shell: &mut Shell| shell.activate_palette_entry(entry))
}

pub(super) fn marked(element: El, selected: bool, palette: &Palette) -> El {
    if selected {
        outline_selected(element.fill(palette.selected_background.into()), palette)
    } else {
        hoverable(element, palette)
    }
}

pub(super) fn render(
    browser: &Browser,
    entry_row: Row,
    entry: Entry,
    selected: bool,
    palette: &Palette,
    scale: f32,
) -> El {
    let cover = cover(browser, &entry_row, ROW_COVER_SIZE, palette);
    let cover = match entry_row.shape {
        TileShape::Square => cover.radius(ROW_COVER_RADIUS),
        TileShape::Round => cover,
    };
    let element = pressable(row(), entry)
        .key(entry_row.id)
        .h(ROW_HEIGHT)
        .px(ROW_PADDING_X)
        .gap(ROW_GAP)
        .radius(ROW_RADIUS)
        .child(cover)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(entry_row.title)
                        .truncate()
                        .motion(Spring::NONE)
                        .font(gpui_text_style(TITLE_SIZE, TITLE_WEIGHT, scale))
                        .color(palette.text.into()),
                )
                .child(
                    text(entry_row.subtitle)
                        .truncate()
                        .motion(Spring::NONE)
                        .font(gpui_scaled_text_style(
                            SUBTITLE_SIZE,
                            REGULAR_WEIGHT,
                            SUBTITLE_LINE,
                            scale,
                        ))
                        .color(palette.muted_text.into()),
                ),
        )
        .children(entry_row.tag.map(|tag| render_tag(tag, palette, scale)))
        .children(
            selected.then(|| side_text(entry_row.hint.to_owned(), palette.accent_text(), scale)),
        )
        .children(
            entry_row
                .length
                .map(|length| side_text(length, palette.muted_text, scale)),
        );
    marked(element, selected, palette)
}
