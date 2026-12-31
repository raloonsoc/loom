use std::borrow::Cow;
use std::collections::HashSet;
use std::ops::Range;

use loom_domain::Track;
use rune::{Cursor, Cx, El, GrowthSpec, ScrollSpec, Spring, SurfaceFit, Tx, col, el, row, text};

use super::super::library::Browser;
use super::super::row_drag::{ReorderableRows, RowsShown};
use super::sheet::SheetScale;
use super::{Player, Shell, format_duration};
use crate::ContrastLevel;
use crate::keymap::{ADD_TO_QUEUE_KEYS, FOCUS_SEARCH_KEYS, shortcut_label};
use crate::visual::fade_edges;
use crate::visual::hoverable;
use crate::visual::outline_selected;
use crate::visual::playing_mark;
use crate::visual::truncated_text;
use crate::{CoverArea, Palette, Rgba};

pub(super) const ROW_ID_PREFIX: &str = "up-next-row";
const LIST_ID: &str = "up-next-list";
pub(super) const COVER_AREA: CoverArea = CoverArea::new(LIST_ID);
const NOW_PLAYING_HEADING: &str = "Now playing";
const NEXT_FROM_HEADING: &str = "Next from";
const NEXT_UP_HEADING: &str = "Next up";
const EMPTY_LABEL: &str = "Nothing else is queued";
const EMPTY_HINT_START: &str = "Queue songs from anywhere: press";
const EMPTY_HINT_MIDDLE: &str = "to search, then";
const EMPTY_HINT_END: &str = "to add the selected result.";
const EMPTY_HINT_GAP: f32 = 4.0;

const HEADING_TOP: f32 = 18.0;
const HEADING_BOTTOM: f32 = 6.0;
const HEADING_SIZE: f32 = 13.0;
const CARD_RADIUS: f32 = 14.0;
const CARD_BORDER: f32 = 1.0;
const ROW_HEIGHT: f32 = 56.0;
const ROW_PADDING_X: f32 = 12.0;
const ROW_RADIUS: f32 = 14.0;
const ROW_GAP: f32 = 13.0;
const THUMB_SIZE: f32 = 42.0;
const THUMB_RADIUS: f32 = 10.0;
const TITLE_SIZE: f32 = 15.0;
const ARTIST_SIZE: f32 = 13.0;
const DURATION_SIZE: f32 = 13.0;
const NORMAL: f32 = 400.0;
const SEMIBOLD: f32 = 600.0;
const COVER_KEY: &str = "up-next-cover";
const TABULAR_FEATURES: [([u8; 4], u16); 1] = [(*b"tnum", 1)];

pub(super) fn row_key(index: usize) -> String {
    format!("{ROW_ID_PREFIX}-{index}")
}

fn empty_hint() -> String {
    format!(
        "{EMPTY_HINT_START} {} {EMPTY_HINT_MIDDLE} {} {EMPTY_HINT_END}",
        shortcut_label(FOCUS_SEARCH_KEYS),
        shortcut_label(ADD_TO_QUEUE_KEYS),
    )
}

pub(super) fn render(
    browser: &Browser,
    player: &Player,
    cx: &Cx<Shell>,
    palette: &Palette,
    scale: SheetScale,
) -> El {
    let count = player.upcoming.len();
    let palette = *palette;
    let mut content =
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(heading(NOW_PLAYING_HEADING, &palette, scale));
    if let Some(track) = player.current() {
        content = content.child(playing_card(browser, player, track, cx, &palette, scale));
    }
    content = content.child(heading(&up_next_heading(player), &palette, scale));
    if count == 0 {
        return content.child(empty_state(&palette, scale));
    }
    let revision = player.queue_revision;
    let list = col()
        .key(LIST_ID)
        .w_full()
        .min_h(0.0)
        .growth(GrowthSpec::default())
        .virtual_rows::<Shell>(
            count,
            scale.px(ROW_HEIGHT),
            move |_, index| Cow::Owned(format!("{LIST_ID}-{index}")),
            move |shell, index| render_row(shell, index, &palette, scale),
        )
        .virtual_rows_version(revision)
        .no_scroll_anchor()
        .on_visible_rows(move |shell: &mut Shell, visible: Range<usize>| {
            let covers = shell.player().map_or_default(|player| {
                player
                    .upcoming
                    .get(visible)
                    .into_iter()
                    .flatten()
                    .filter_map(|id| player.tracks.get(id))
                    .filter_map(|track| track.cover_art.clone())
                    .collect::<HashSet<_>>()
            });
            if let Some(browser) = shell.browser_mut() {
                browser.covers.show(COVER_AREA, covers);
            }
            false
        })
        .on_unmount(|shell: &mut Shell, _| {
            if let Some(browser) = shell.browser_mut() {
                browser.covers.hide(COVER_AREA);
            }
        });
    let viewport = fade_edges(
        &palette,
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .no_scroll_anchor()
            .child(list),
    );
    content.child(viewport)
}

fn empty_state(palette: &Palette, scale: SheetScale) -> El {
    col()
        .px(scale.px(ROW_PADDING_X))
        .gap(scale.px(EMPTY_HINT_GAP))
        .child(
            text(EMPTY_LABEL)
                .w_full()
                .wrap()
                .font(scale.text(ARTIST_SIZE, NORMAL))
                .color(palette.muted_text.into()),
        )
        .child(
            text(empty_hint())
                .w_full()
                .wrap()
                .font(scale.text(ARTIST_SIZE, NORMAL))
                .color(palette.muted_text.into()),
        )
}

fn heading(label: &str, palette: &Palette, scale: SheetScale) -> El {
    text(label.to_owned())
        .w_full()
        .pt(scale.px(HEADING_TOP))
        .pb(scale.px(HEADING_BOTTOM))
        .px(scale.px(ROW_PADDING_X))
        .truncate()
        .font(scale.text(HEADING_SIZE, SEMIBOLD))
        .color(palette.muted_text.into())
}

fn up_next_heading(player: &Player) -> String {
    let album = player.current().and_then(|track| track.album_id.as_ref());
    let same_album = album.is_some()
        && player
            .upcoming
            .iter()
            .filter_map(|id| player.tracks.get(id))
            .all(|track| track.album_id.as_ref() == album);
    let name = player.current().and_then(|track| track.album.as_deref());
    match name {
        Some(name) if same_album => format!("{NEXT_FROM_HEADING} {name}"),
        Some(_) | None => NEXT_UP_HEADING.to_owned(),
    }
}

fn playing_card(
    browser: &Browser,
    player: &Player,
    track: &Track,
    cx: &Cx<Shell>,
    palette: &Palette,
    scale: SheetScale,
) -> El {
    let row = track_row(browser, track, palette, scale).radius(scale.px(CARD_RADIUS));
    let row = match palette.contrast {
        ContrastLevel::Standard => row.fill(palette.selected_background.into()),
        ContrastLevel::Increased => ringed(row, palette, palette.playing_accent),
        ContrastLevel::Theme(theme) => ringed(row, palette, theme.highlight),
    };
    row.child(playing_mark("playing-mark", player.state, palette, cx))
}

fn ringed(row: El, palette: &Palette, ring: Rgba) -> El {
    row.border_layout()
        .border(CARD_BORDER, ring.into())
        .fill(palette.positive_surface.into())
}

fn render_row(shell: &Shell, index: usize, palette: &Palette, scale: SheetScale) -> El {
    let Some(player) = shell.player() else {
        return el();
    };
    let Some(id) = player.upcoming.get(index).cloned() else {
        return el();
    };
    let Some(track) = player.tracks.get(&id) else {
        return el();
    };
    let Some(browser) = shell.browser() else {
        return el();
    };
    let mut line = track_row(browser, track, palette, scale);
    if let Some(duration) = track.duration.map(format_duration) {
        line = line.child(
            text(duration)
                .shrink_by(0.0)
                .font(scale.text(DURATION_SIZE, NORMAL))
                .font_features(TABULAR_FEATURES)
                .color(palette.muted_text.into()),
        );
    }
    let jump = id.clone();
    let line = if shell.row_drop_hover == Some((LIST_ID, index)) {
        outline_selected(line.fill(palette.selected_background.into()), palette)
    } else {
        hoverable(line, palette)
    };
    let draggable = ReorderableRows {
        list: LIST_ID,
        shown: RowsShown::Queue {
            revision: player.queue_revision,
        },
        count: player.upcoming.len(),
        palette: *palette,
        scale: scale.device(),
    }
    .attach(line, index, track.title.clone(), |shell, from, to, _| {
        shell.move_upcoming(from, to);
    });
    let clickable = draggable
        .key(row_key(index))
        .radius(scale.px(ROW_RADIUS))
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .focusable(false)
        .on_press(move |shell: &mut Shell, _: &mut Tx| shell.jump_to(jump.clone()));
    row().w_full().child(clickable)
}

fn track_row(browser: &Browser, track: &Track, palette: &Palette, scale: SheetScale) -> El {
    let mut info = col()
        .grow(1.0)
        .min_w(0.0)
        .child(truncated_text(&track.title).font(scale.text(TITLE_SIZE, SEMIBOLD)));
    if let Some(artist) = track.artists.display.as_deref() {
        info = info.child(
            truncated_text(artist)
                .font(scale.text(ARTIST_SIZE, NORMAL))
                .color(palette.muted_text.into()),
        );
    }
    row()
        .w_full()
        .h(scale.px(ROW_HEIGHT))
        .px(scale.px(ROW_PADDING_X))
        .items_center()
        .gap(scale.px(ROW_GAP))
        .motion(Spring::NONE)
        .child(cover_frame(browser, track, palette, scale))
        .child(info)
}

fn cover_frame(browser: &Browser, track: &Track, palette: &Palette, scale: SheetScale) -> El {
    let frame = el()
        .size(scale.px(THUMB_SIZE), scale.px(THUMB_SIZE))
        .shrink_by(0.0)
        .radius(scale.px(THUMB_RADIUS))
        .fill(palette.icon_surface.into());
    let Some(id) = track.cover_art.clone() else {
        return frame;
    };
    let loaded = browser.covers.image(&id);
    let frame = match loaded {
        Some(image) => frame.pixels_fit(image.pixels(), SurfaceFit::Fill),
        None => frame,
    };
    let cover_id = id.clone();
    frame
        .key(format!("{COVER_KEY}-{id}"))
        .on_mount(move |shell: &mut Shell, _| {
            if let Some(browser) = shell.browser_mut() {
                browser.covers.cover(&cover_id);
            }
        })
}
