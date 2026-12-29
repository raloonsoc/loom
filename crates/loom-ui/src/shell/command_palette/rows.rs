use std::collections::HashSet;
use std::time::Duration;

use loom_cache::LyricsMatch;
use loom_domain::{CoverArtId, MatchField, Ranked};
use rune::{Cursor, El, Spring, col, row, text};

use super::entries::{Entry, Filter, Found, entries as listed_entries};
use crate::shell::album_page::format_duration;
use crate::shell::{Browser, Shell};
use crate::theme::gpui_text_style;
use crate::visual::hoverable;
use crate::visual::outline_selected;
use crate::{ActiveTheme, IconName, Palette, TileShape, render_cover};

pub(in crate::shell) const SONG_ROW_PREFIX: &str = "palette-song";
pub(in crate::shell) const ALBUM_ROW_PREFIX: &str = "palette-album";
pub(in crate::shell) const ARTIST_ROW_PREFIX: &str = "palette-artist";
pub(in crate::shell) const TOP_RESULT_ID: &str = "palette-top-result";
pub(in crate::shell) const LYRICS_ROW_PREFIX: &str = "palette-lyrics";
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
const TAG_BORDER: f32 = 1.0;
const TITLE_SIZE: f32 = 14.0;
const SUBTITLE_SIZE: f32 = 12.0;
const REGULAR_WEIGHT: f32 = 400.0;

pub(super) struct Row {
    id: String,
    title: String,
    subtitle: String,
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

fn subtitle(kind: &'static str, credit: Option<&str>) -> String {
    match credit {
        Some(credit) if !credit.is_empty() => format!("{kind}{KIND_SEPARATOR}{credit}"),
        Some(_) | None => kind.to_owned(),
    }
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
            Row {
                id,
                title: item.title.clone(),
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
                title: item.name.clone(),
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
                title: track.title.clone(),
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
                title: item.name.clone(),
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

fn render_tag(tag: &'static str, palette: &Palette, scale: f32) -> El {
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

fn render_hint(hint: &'static str, palette: &Palette, scale: f32) -> El {
    text(hint)
        .shrink_by(0.0)
        .motion(Spring::NONE)
        .font(gpui_text_style(TAG_SIZE, REGULAR_WEIGHT, scale))
        .color(palette.accent_text().into())
}

fn cover(
    browser: &Browser,
    id: Option<&CoverArtId>,
    placeholder: IconName,
    size: f32,
    shape: TileShape,
    palette: &Palette,
    row_id: &str,
) -> El {
    let image = id.and_then(|id| browser.covers.image(id));
    let frame = render_cover(image, placeholder, size, shape, palette);
    let Some(id) = id.cloned() else {
        return frame;
    };
    frame
        .key(format!("{row_id}-{id}"))
        .on_mount(move |shell: &mut Shell, _| {
            if let Some(browser) = shell.browser_mut() {
                browser.covers.cover(&id);
            }
        })
}

pub(super) fn render(
    browser: &Browser,
    entry_row: Row,
    place: RowPlace,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let RowPlace {
        entry,
        top,
        selected,
    } = place;
    let (height, cover_size) = if top {
        (TOP_ROW_HEIGHT, TOP_COVER_SIZE)
    } else {
        (ROW_HEIGHT, ROW_COVER_SIZE)
    };
    let mut element = row()
        .key(entry_row.id.clone())
        .shrink_by(0.0)
        .h(height)
        .px(ROW_PADDING_X)
        .items_center()
        .gap(ROW_GAP)
        .radius(ROW_RADIUS)
        .motion(Spring::NONE)
        .cursor(Cursor::Pointer)
        .focusable(false)
        .preserve_focus_on_press(true)
        .on_press(move |shell: &mut Shell| shell.activate_palette_entry(entry))
        .child(cover(
            browser,
            entry_row.cover.as_ref(),
            entry_row.placeholder,
            cover_size,
            entry_row.shape,
            palette,
            &entry_row.id,
        ))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(entry_row.title)
                        .truncate()
                        .motion(Spring::NONE)
                        .font(gpui_text_style(TITLE_SIZE, REGULAR_WEIGHT, scale))
                        .color(palette.text.into()),
                )
                .child(
                    text(entry_row.subtitle)
                        .truncate()
                        .motion(Spring::NONE)
                        .font(gpui_text_style(SUBTITLE_SIZE, REGULAR_WEIGHT, scale))
                        .color(palette.muted_text.into()),
                ),
        )
        .children(entry_row.tag.map(|tag| render_tag(tag, palette, scale)))
        .children(selected.then(|| render_hint(entry_row.hint, palette, scale)));
    if selected {
        element = outline_selected(element.fill(palette.selected_background.into()), palette);
    } else {
        element = hoverable(element, palette);
    }
    element
}
