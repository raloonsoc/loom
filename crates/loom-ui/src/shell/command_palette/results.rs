use loom_domain::ResultKind;
use rune::{El, Spring, col, row, text};

use super::entries::{Entry, Filter, Found, Line, Section, lines};
use super::rows::{self, Row};
use super::{CommandPalette, Results, best_result};
use crate::shell::Browser;
use crate::theme::gpui_text_style;
use crate::{ActiveTheme, Palette};

const STATUS_ID: &str = "palette-status";
const ARTISTS_ID: &str = "palette-artists";

const HINT: &str = "Find songs, albums, and artists on your server.";
const SEARCHING_LABEL: &str = "Searching…";
const FAILED_LABEL: &str = "Couldn't search the server.";
const NO_RESULTS_PREFIX: &str = "No results for";
const SONGS_HEADING: &str = "Songs";
const ALBUMS_HEADING: &str = "Albums";
const ARTISTS_HEADING: &str = "Artists";
const LYRICS_HEADING: &str = "In lyrics";

const STATUS_PADDING_X: f32 = 12.0;
const STATUS_PADDING_Y: f32 = 14.0;
const STATUS_SIZE: f32 = 14.0;
const REGULAR_WEIGHT: f32 = 400.0;
const HEADING_SIZE: f32 = 13.0;
const HEADING_WEIGHT: f32 = 600.0;
const HEADING_PADDING_X: f32 = 12.0;
const HEADING_PADDING_TOP: f32 = 14.0;
const HEADING_PADDING_BOTTOM: f32 = 4.0;
const FACES_GAP: f32 = 6.0;
const FACES_PADDING_X: f32 = 6.0;
const FACE_HEIGHT: f32 = 48.0;
const FACE_PADDING_LEFT: f32 = 6.0;
const FACE_PADDING_RIGHT: f32 = 14.0;
const FACE_GAP: f32 = 9.0;
const FACE_SIZE: f32 = 36.0;
const FACE_TITLE_SIZE: f32 = 13.0;

const fn section_key(section: Section) -> &'static str {
    match section {
        Section::Kind(ResultKind::Song) => "palette-heading-songs",
        Section::Kind(ResultKind::Album) => "palette-heading-albums",
        Section::Kind(ResultKind::Artist) => "palette-heading-artists",
        Section::Lyrics => "palette-heading-lyrics",
    }
}

const fn section_heading(section: Section) -> &'static str {
    match section {
        Section::Kind(ResultKind::Song) => SONGS_HEADING,
        Section::Kind(ResultKind::Album) => ALBUMS_HEADING,
        Section::Kind(ResultKind::Artist) => ARTISTS_HEADING,
        Section::Lyrics => LYRICS_HEADING,
    }
}

fn render_status(message: String, palette: &Palette, scale: f32) -> El {
    col()
        .key(STATUS_ID)
        .w_full()
        .px(STATUS_PADDING_X)
        .py(STATUS_PADDING_Y)
        .child(
            text(message)
                .w_full()
                .wrap()
                .motion(Spring::NONE)
                .font(gpui_text_style(STATUS_SIZE, REGULAR_WEIGHT, scale))
                .color(palette.muted_text.into()),
        )
}

fn render_heading(section: Section, palette: &Palette, scale: f32) -> El {
    row()
        .key(section_key(section))
        .shrink_by(0.0)
        .px(HEADING_PADDING_X)
        .pt(HEADING_PADDING_TOP)
        .pb(HEADING_PADDING_BOTTOM)
        .child(
            text(section_heading(section))
                .motion(Spring::NONE)
                .font(gpui_text_style(HEADING_SIZE, HEADING_WEIGHT, scale))
                .color(palette.muted_text.into()),
        )
}

fn render_face(
    browser: &Browser,
    artist: Row,
    entry: Entry,
    selected: bool,
    palette: &Palette,
    scale: f32,
) -> El {
    let face = rows::pressable(row(), entry)
        .key(artist.id.clone())
        .h(FACE_HEIGHT)
        .max_w_full()
        .pl(FACE_PADDING_LEFT)
        .pr(FACE_PADDING_RIGHT)
        .gap(FACE_GAP)
        .radius(FACE_HEIGHT / 2.0)
        .child(rows::cover(browser, &artist, FACE_SIZE, palette))
        .child(
            text(artist.title)
                .truncate()
                .min_w(0.0)
                .motion(Spring::NONE)
                .font(gpui_text_style(FACE_TITLE_SIZE, HEADING_WEIGHT, scale))
                .color(palette.text.into()),
        );
    rows::marked(face, selected, palette)
}

fn render_found(
    browser: &Browser,
    palette_state: &CommandPalette,
    found: &Found,
    theme: &ActiveTheme,
    scale: f32,
) -> Vec<El> {
    let palette = &theme.palette;
    let mut shown = Vec::new();
    let mut faces = Vec::new();
    for line in lines(found, palette_state.filter) {
        match line {
            Line::Heading(section) => {
                shown.extend(faces_row(&mut faces));
                shown.push(render_heading(section, palette, scale));
            }
            Line::Row {
                entry,
                top,
                position,
            } => {
                let Some(result) = rows::row_for(found, entry, top) else {
                    continue;
                };
                let selected = position == palette_state.selected;
                if top {
                    shown.push(best_result::render(
                        browser, result, entry, selected, theme, scale,
                    ));
                } else if matches!(entry, Entry::Artist(_)) && palette_state.filter == Filter::All {
                    faces.push(render_face(
                        browser, result, entry, selected, palette, scale,
                    ));
                } else {
                    shown.push(rows::render(
                        browser, result, entry, selected, palette, scale,
                    ));
                }
            }
        }
    }
    shown.extend(faces_row(&mut faces));
    shown
}

fn faces_row(faces: &mut Vec<El>) -> Option<El> {
    (!faces.is_empty()).then(|| {
        row()
            .key(ARTISTS_ID)
            .w_full()
            .shrink_by(0.0)
            .flex_wrap()
            .gap(FACES_GAP)
            .px(FACES_PADDING_X)
            .children(faces.drain(..))
    })
}

pub(super) fn render(
    browser: &Browser,
    palette_state: &CommandPalette,
    theme: &ActiveTheme,
    scale: f32,
) -> Vec<El> {
    let status = |message: String| vec![render_status(message, &theme.palette, scale)];
    match &palette_state.results {
        Results::Idle => status(HINT.to_owned()),
        Results::Searching => status(SEARCHING_LABEL.to_owned()),
        Results::Failed => status(FAILED_LABEL.to_owned()),
        Results::Ready { query, found } if found.is_empty() => {
            status(format!("{NO_RESULTS_PREFIX} “{query}”."))
        }
        Results::Ready { found, .. } => render_found(browser, palette_state, found, theme, scale),
    }
}
