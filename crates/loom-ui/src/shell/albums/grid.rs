use std::ops::Range;

use rune::{Cursor, El, Spring, TextDecoration, col, el, row};

use super::super::album_tile::{COLUMN_GAP, ROW_GAP};
use super::super::cover_flight::CoverFlight;
use super::super::cover_marks::playing_marks;
use super::{GRID_KEY, Location, PlayingAlbum, Shell, album_playing_state, cover, with_menu};
use crate::{AlbumSubtitle, Tile, TileStyle};

pub(super) fn render_row(
    shell: &Shell,
    location: Location,
    range: Range<usize>,
    style: &TileStyle,
    width: f32,
    playing: Option<&PlayingAlbum>,
) -> El {
    let Some(browser) = shell.browser() else {
        return el();
    };
    let area = format!("{GRID_KEY}-{}", range.len());
    let cards = range.filter_map(|index| {
        let album = location.album(shell, index)?;
        let flight = CoverFlight::new(location.page, &area, index, album);
        let flight_key = flight.key.clone();
        let tile = Tile {
            flight: Some(&flight_key),
            ..Tile::album(album, AlbumSubtitle::Artist, cover(browser, album))
        };
        let subtitle = style.subtitle(&tile.subtitle);
        let artist_line = if let Some(artist) = album.artists.primary_id() {
            let artist = artist.clone();
            col()
                .key("album-card-artist")
                .hover_group_pointer()
                .child(subtitle.group_opacity(1.0, 0.0))
                .child(
                    style
                        .subtitle(&tile.subtitle)
                        .pin(Some(0.0), Some(0.0), Some(0.0), None)
                        .text_decoration(TextDecoration::underline(0..tile.subtitle.len()))
                        .group_opacity(0.0, 1.0),
                )
                .cursor(Cursor::Pointer)
                .on_press(move |shell: &mut Shell| shell.open_artist(artist.clone()))
                .focusable(false)
        } else {
            subtitle
        };
        let marks = album_playing_state(playing, album)
            .map(|playing| playing_marks(playing, &style.palette));
        let id = album.id.clone();
        let card = tile
            .render_card(width, style, artist_line, marks)
            .key(id.as_ref())
            .on_press(move |shell: &mut Shell| {
                shell.open_album_from_cover(id.clone(), flight.clone());
            })
            .focusable(false);
        Some(with_menu(card, album))
    });
    row()
        .w_full()
        .h(style.height(width) + ROW_GAP)
        .items_start()
        .gap(COLUMN_GAP)
        .pb(ROW_GAP)
        .motion(Spring::NONE)
        .children(cards)
}
