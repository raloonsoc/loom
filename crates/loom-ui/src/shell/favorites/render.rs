use loom_domain::{Album, Artist};
use rune::{Cx, El, ScrollSpec, Tx, col, row, text};

use super::super::album_tile::{COLUMN_GAP, PAGE_PADDING};
use super::super::cover_flight::CoverFlight;
use super::super::{MenuTarget, PageScroll, Shell};
use super::{
    ALBUM_TILE_PREFIX, ALBUMS_HEADING, ARTIST_TILE_PREFIX, ARTISTS_HEADING, EMPTY_LABEL,
    FAILED_LABEL, FavoritesState, FavoritesView, LOADING_LABEL, SONGS_HEADING, TITLE, subtitle,
};
use crate::theme::gpui_text_style;
use crate::visual::fade_edges;
use crate::{
    ActiveTheme, AlbumSubtitle, Palette, Tile, TileStyle, page_section, status_text, tile_width,
};

const PAGE_ID: &str = "favorites-page";
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const SECTION_GAP: f32 = 32.0;
const HEADER_GAP: f32 = 4.0;
const ARTISTS_SECTION_KEY: &str = "favorites-section-artists";
const ALBUMS_SECTION_KEY: &str = "favorites-section-albums";
const SONGS_SECTION_KEY: &str = "favorites-section-songs";
const TITLE_SIZE: f32 = 32.0;
const TITLE_WEIGHT: f32 = 700.0;
const SUBTITLE_SIZE: f32 = 14.0;
const SUBTITLE_WEIGHT: f32 = 400.0;

pub(in crate::shell) fn render(
    shell: &Shell,
    cx: &Cx<Shell>,
    scroll: &PageScroll,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let Some(view) = shell.browser().map(|browser| &browser.favorites) else {
        return rune::el();
    };
    let palette = theme.palette;
    let style = TileStyle {
        palette,
        scale,
        reduced_motion: cx.is_reduced_motion(),
    };
    let content = col()
        .key(PAGE_ID)
        .w_full()
        .padding(PAGE_PADDING)
        .pb(PAGE_BOTTOM_PADDING)
        .gap(SECTION_GAP)
        .child(header(view, &palette, scale))
        .child(items(shell, view, cx, theme, &style))
        .on_mount(|shell: &mut Shell, _: &mut Tx| shell.sync_favorites_covers())
        .on_unmount(|shell: &mut Shell, _| shell.hide_favorites_covers());
    let viewport = fade_edges(
        &palette,
        col()
            .w_full()
            .h_full()
            .scroll(ScrollSpec::default())
            .mount_whole()
            .fill(palette.page_surface.into())
            .child(content),
    );
    scroll.attach(viewport)
}

fn header(view: &FavoritesView, palette: &Palette, scale: f32) -> El {
    col()
        .w_full()
        .gap(HEADER_GAP)
        .child(
            text(TITLE)
                .w_full()
                .wrap()
                .font(gpui_text_style(TITLE_SIZE, TITLE_WEIGHT, scale))
                .color(palette.text.into()),
        )
        .child(
            text(subtitle(view))
                .w_full()
                .wrap()
                .font(gpui_text_style(SUBTITLE_SIZE, SUBTITLE_WEIGHT, scale))
                .color(palette.muted_text.into()),
        )
}

fn items(
    shell: &Shell,
    view: &FavoritesView,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    style: &TileStyle,
) -> El {
    let palette = &style.palette;
    let (artists, albums) = match &view.state {
        FavoritesState::Loading => return status_text(LOADING_LABEL, palette, style.scale),
        FavoritesState::Failed => return status_text(FAILED_LABEL, palette, style.scale),
        FavoritesState::Ready { artists, albums } => (artists.as_slice(), albums.as_slice()),
    };
    let has_tracks = !view.tracks.tracks().is_empty();
    if artists.is_empty() && albums.is_empty() && !has_tracks {
        return status_text(EMPTY_LABEL, palette, style.scale);
    }
    let mut sections = Vec::new();
    if !artists.is_empty() {
        let tiles = artist_tiles(shell, artists, style, shell.page_width(cx));
        sections.push(
            page_section(ARTISTS_HEADING, tiles, palette, style.scale).key(ARTISTS_SECTION_KEY),
        );
    }
    if !albums.is_empty() {
        let tiles = album_tiles(shell, albums, style, shell.page_width(cx));
        sections.push(
            page_section(ALBUMS_HEADING, tiles, palette, style.scale).key(ALBUMS_SECTION_KEY),
        );
    }
    if has_tracks {
        sections.push(
            page_section(
                SONGS_HEADING,
                view.tracks.render(cx, theme),
                palette,
                style.scale,
            )
            .key(SONGS_SECTION_KEY),
        );
    }
    col().w_full().gap(SECTION_GAP).children(sections)
}

fn artist_tiles(shell: &Shell, artists: &[Artist], style: &TileStyle, page_width: f32) -> El {
    let Some(browser) = shell.browser() else {
        return row();
    };
    let width = tile_width(page_width);
    row()
        .w_full()
        .flex_wrap()
        .gap(COLUMN_GAP)
        .children(artists.iter().enumerate().map(|(index, artist)| {
            let cover = artist
                .cover_art
                .as_ref()
                .and_then(|id| browser.covers.image(id));
            let id = artist.id.clone();
            Tile::artist(artist, cover)
                .render(width, style, move |shell: &mut Shell, _: &mut Tx| {
                    shell.open_artist(id.clone());
                })
                .key(format!("{ARTIST_TILE_PREFIX}-{index}"))
        }))
}

fn album_tiles(shell: &Shell, albums: &[Album], style: &TileStyle, page_width: f32) -> El {
    let Some(browser) = shell.browser() else {
        return row();
    };
    let width = tile_width(page_width);
    let page = shell.shown_page_id();
    row()
        .w_full()
        .flex_wrap()
        .gap(COLUMN_GAP)
        .children(albums.iter().enumerate().map(|(index, album)| {
            let cover = album
                .cover_art
                .as_ref()
                .and_then(|id| browser.covers.image(id));
            let id = album.id.clone();
            let target = MenuTarget::Album(Box::new(album.clone()));
            let flight = page.map(|page| CoverFlight::new(page, ALBUM_TILE_PREFIX, index, album));
            let flight_key = flight.as_ref().map(|flight| flight.key.clone());
            Tile {
                flight: flight_key.as_deref(),
                ..Tile::album(album, AlbumSubtitle::Artist, cover)
            }
            .render(
                width,
                style,
                move |shell: &mut Shell, _: &mut Tx| match &flight {
                    Some(flight) => shell.open_album_from_cover(id.clone(), flight.clone()),
                    None => shell.open_album(id.clone()),
                },
            )
            .key(format!("{ALBUM_TILE_PREFIX}-{index}"))
            .on_secondary_press(move |shell: &mut Shell, point, tx| {
                shell.open_action_menu(target.clone(), (point.x, point.y), tx);
            })
        }))
}
