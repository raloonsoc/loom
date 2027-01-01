use std::cmp::Reverse;
use std::collections::HashSet;

use loom_domain::{Album, CoverArtId, HomeShelf};
use rune::{Cursor, El, Spring, Tx, col, el, row, text};

use super::Home;
use super::featured_card::CARD_HEIGHT;
use super::render::cover_scope;
use super::shelves::{HEADING_LINE, RowContext, row_heading};
use crate::shell::Shell;
use crate::shell::album_tile::{TileShape, render_cover};
use crate::theme::gpui_scaled_text_style;
use crate::visual::{hoverable, surface_press, truncated_text};
use crate::{CoverCache, IconName, Palette};

pub(super) const HEADING: &str = "Jump back in";
pub(super) const ROW_PREFIX: &str = "home-recent";
const VISIBLE_ALBUMS: usize = 6;
const ROWS_BESIDE: f32 = 3.0;
const MOST_COLUMNS: u16 = 3;
const LEAST_TILE_WIDTH: f32 = 190.0;
const TILE_GAP: f32 = 10.0;
const TILE_HEIGHT: f32 =
    (CARD_HEIGHT - HEADING_LINE - HEADING_GAP - (ROWS_BESIDE - 1.0) * TILE_GAP) / ROWS_BESIDE;
const TILE_RADIUS: f32 = 16.0;
const TILE_PADDING_LEFT: f32 = 8.0;
const TILE_PADDING_RIGHT: f32 = 10.0;
const HEADING_GAP: f32 = 10.0;
const COVER_SIZE: f32 = 52.0;
const COVER_RADIUS: f32 = 10.0;
const COVER_GAP: f32 = 11.0;
const NAME_SIZE: f32 = 13.0;
const NAME_WEIGHT: f32 = 600.0;
const NAME_LINE: f32 = 1.31;
const NAME_LINES: usize = 2;
const ARTIST_SIZE: f32 = 12.0;
const ARTIST_WEIGHT: f32 = 400.0;
const ARTIST_LINE: f32 = 1.34;

pub(super) fn most_recent_first(albums: &mut [Album]) {
    albums.sort_by_key(|album| Reverse(album.last_played));
}

pub(super) fn width_of(columns: u16) -> f32 {
    f32::from(columns) * LEAST_TILE_WIDTH + f32::from(columns - 1) * TILE_GAP
}

pub(super) fn columns_in(width: f32) -> u16 {
    (1..=MOST_COLUMNS)
        .rev()
        .find(|&columns| width_of(columns) <= width)
        .unwrap_or(1)
}

pub(super) fn render_recently_played(
    home: &Home,
    covers: &CoverCache<Shell>,
    ctx: &RowContext<'_>,
    columns: u16,
) -> Option<El> {
    let albums = home.shelves.get(&HomeShelf::RecentlyPlayed)?;
    if albums.is_empty() {
        return None;
    }
    let shown = &albums[..albums.len().min(VISIBLE_ALBUMS)];
    let palette = &ctx.theme.palette;
    let columns = usize::from(columns);
    let rows = shown.chunks(columns).enumerate().map(|(line, albums)| {
        let tiles = albums
            .iter()
            .enumerate()
            .map(|(place, album)| tile(line * columns + place, album, covers, palette, ctx.scale));
        let missing = columns - albums.len();
        row()
            .key(format!("{ROW_PREFIX}-line-{line}"))
            .w_full()
            .h(TILE_HEIGHT)
            .gap(TILE_GAP)
            .children(tiles)
            .children((0..missing).map(|_| share_of_the_row(el())))
    });
    let ids: HashSet<CoverArtId> = shown
        .iter()
        .filter_map(|album| album.cover_art.clone())
        .collect();
    let scoped = cover_scope(
        ROW_PREFIX,
        home.cover_revision(ROW_PREFIX),
        ctx.owner,
        ids,
        col().w_full().gap(TILE_GAP).children(rows),
    );
    Some(
        col()
            .w_full()
            .gap(HEADING_GAP)
            .child(row_heading(HEADING, palette, ctx.scale))
            .child(scoped),
    )
}

fn share_of_the_row(element: El) -> El {
    element.grow(1.0).flex_basis(0.0).min_w(0.0)
}

fn tile(
    position: usize,
    album: &Album,
    covers: &CoverCache<Shell>,
    palette: &Palette,
    scale: f32,
) -> El {
    let id = album.id.clone();
    let cover = render_cover(
        album.cover_art.as_ref().and_then(|art| covers.image(art)),
        IconName::Album,
        COVER_SIZE,
        TileShape::Square,
        palette,
    )
    .radius(COVER_RADIUS);
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .child(
            text(album.name.clone())
                .w_full()
                .wrap()
                .max_lines(NAME_LINES)
                .motion(Spring::NONE)
                .font(gpui_scaled_text_style(
                    NAME_SIZE,
                    NAME_WEIGHT,
                    NAME_LINE,
                    scale,
                ))
                .color(palette.text.into()),
        )
        .child(
            truncated_text(album.artists.display.as_deref().unwrap_or_default())
                .w_full()
                .motion(Spring::NONE)
                .font(gpui_scaled_text_style(
                    ARTIST_SIZE,
                    ARTIST_WEIGHT,
                    ARTIST_LINE,
                    scale,
                ))
                .color(palette.muted_text.into()),
        );
    let tile = share_of_the_row(hoverable(row(), palette))
        .key(format!("{ROW_PREFIX}-{position}"))
        .h_full()
        .pl(TILE_PADDING_LEFT)
        .pr(TILE_PADDING_RIGHT)
        .items_center()
        .gap(COVER_GAP)
        .radius(TILE_RADIUS)
        .fill(palette.icon_surface.into())
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .on_press(move |shell: &mut Shell, _: &mut Tx| shell.open_album(id.clone()))
        .focusable(false)
        .child(cover)
        .child(words);
    surface_press(tile)
}

#[cfg(test)]
mod tests {
    use super::{columns_in, width_of};

    #[test]
    fn a_wider_page_gets_more_columns_up_to_three() {
        for (width, columns) in [(100.0, 1), (389.0, 1), (390.0, 2), (589.0, 2), (4000.0, 3)] {
            assert_eq!(columns_in(width), columns, "{width}");
        }
        assert_eq!(width_of(2).to_bits(), 390.0_f32.to_bits());
    }
}
