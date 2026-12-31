use std::time::Duration;

use rune::{Cursor, El, Spring, col, el, row, text};

use super::super::cover_marks::playing_veil;
use super::PlayingAlbum;
use super::{Location, Shell, TileStyle, cover, with_menu};
use crate::theme::gpui_text_style;
use crate::visual::hoverable;
use crate::{IconName, TileShape, render_cover};

pub(super) const ROW_HEIGHT: f32 = 60.0;
const ROW_PADDING_X: f32 = 12.0;
const ROW_GAP: f32 = 14.0;
const ROW_RADIUS: f32 = 14.0;
const COVER_KEY: &str = "list-cover";
const COVER_SIZE: f32 = 44.0;
const COVER_RADIUS: f32 = 10.0;
const TEXT_GAP: f32 = 2.0;
const DETAIL_SIZE: f32 = 13.0;
const DETAIL_WEIGHT: f32 = 400.0;
const YEAR_WIDTH: f32 = 56.0;
const SONGS_WIDTH: f32 = 88.0;
const DURATION_WIDTH: f32 = 64.0;
const SECONDS_PER_MINUTE: u64 = 60;

pub(super) fn render_row(
    shell: &Shell,
    location: Location,
    index: usize,
    style: &TileStyle,
    playing: Option<&PlayingAlbum>,
) -> El {
    let (Some(browser), Some(album)) = (shell.browser(), location.album(shell, index)) else {
        return el();
    };
    let image = cover(browser, album);
    let detail = |width: f32, value: Option<String>| {
        row().w(width).shrink_by(0.0).children(value.map(|value| {
            text(value)
                .font(gpui_text_style(DETAIL_SIZE, DETAIL_WEIGHT, style.scale))
                .color(style.palette.muted_text.into())
        }))
    };
    let playing = playing
        .filter(|(playing, _, _)| playing == &album.id)
        .map(|(_, _, heights)| *heights);
    let name = style.name(&album.name);
    let name = if playing.is_some() {
        name.color(style.palette.playing_accent.into())
    } else {
        name
    };
    let veil = playing.map(|heights| playing_veil(heights, COVER_RADIUS, &style.palette));
    let id = album.id.clone();
    let content = with_menu(hoverable(row(), &style.palette), album)
        .key(id.as_ref())
        .w_full()
        .h(ROW_HEIGHT)
        .px(ROW_PADDING_X)
        .gap(ROW_GAP)
        .items_center()
        .radius(ROW_RADIUS)
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .on_press(move |shell: &mut Shell| shell.open_album(id.clone()))
        .focusable(false)
        .child(
            render_cover(
                image,
                IconName::Album,
                COVER_SIZE,
                TileShape::Square,
                &style.palette,
            )
            .key(COVER_KEY)
            .radius(COVER_RADIUS)
            .children(veil),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(TEXT_GAP)
                .child(name)
                .child(style.subtitle(album.artists.display.as_deref().unwrap_or_default())),
        )
        .child(detail(YEAR_WIDTH, album.year.map(|year| year.to_string())))
        .child(detail(SONGS_WIDTH, album.track_count.map(song_count)))
        .child(detail(DURATION_WIDTH, album.duration.map(format_duration)).justify_end());
    row().w_full().h(ROW_HEIGHT).child(content)
}

fn song_count(count: u32) -> String {
    let noun = if count == 1 { "song" } else { "songs" };
    format!("{count} {noun}")
}

fn format_duration(duration: Duration) -> String {
    let seconds = duration.as_secs();
    format!(
        "{}:{:02}",
        seconds / SECONDS_PER_MINUTE,
        seconds % SECONDS_PER_MINUTE
    )
}
