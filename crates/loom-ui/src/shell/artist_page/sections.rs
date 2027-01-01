use std::collections::HashSet;

use loom_domain::{Album, Artist, ArtistDetail, CoverArtId};
use rune::{Cursor, Cx, El, Spring, Tx, col, row, text};

use super::{ArtistPage, FEW_TOP_SONGS, TopSongsShown, covers};
use crate::shell::Shell;
use crate::shell::action_menu::MenuTarget;
use crate::shell::album_tile::{AlbumSubtitle, COLUMN_GAP, Tile, TileStyle, album_grid_layout};
use crate::shell::cover_flight::CoverFlight;
use crate::shell::library::PageId;
use crate::shell::track_table::{ROW_HEIGHT, RowWidth};
use crate::theme::gpui_text_style;
use crate::visual::{page_section_with, status_text};
use crate::{ActiveTheme, Browser, Palette};

pub(super) const ALBUM_TILE_PREFIX: &str = "artist-album";
pub(super) const SINGLE_TILE_PREFIX: &str = "artist-single";
pub(super) const SIMILAR_TILE_PREFIX: &str = "similar-artist";
pub(super) const TOP_SONGS_TOGGLE_ID: &str = "artist-top-songs-toggle";
const BIOGRAPHY_HEADING: &str = "About";
const TOP_SONGS_HEADING: &str = "Top songs";
const TOP_SONGS_LOADING_LABEL: &str = "Loading songs…";
const EXPECTED_ROWS: f32 = 5.0;
const ALBUMS_HEADING: &str = "Albums";
const SINGLES_HEADING: &str = "Singles & EPs";
const SIMILAR_ARTISTS_HEADING: &str = "Similar artists";
const SHOW_ALL_LABEL: &str = "Show all";
const SHOW_LESS_LABEL: &str = "Show less";
const TOGGLE_SIZE: f32 = 13.0;
const TEXT_WEIGHT: f32 = 400.0;
const SECTION_GAP: f32 = 36.0;
const BESIDE_GAP: f32 = 32.0;
const BESIDE_SHARE: f32 = 0.52;
const BESIDE_ALBUMS: usize = 2;
const BESIDE_COLUMNS: f32 = 2.0;
const LEAST_ROOM_BESIDE: f32 = 820.0;
const LEAST_WIDE_ROWS: f32 = 560.0;
const BIOGRAPHY_SIZE: f32 = 15.0;
const BIOGRAPHY_MAX_WIDTH: f32 = 620.0;
const SECTIONS_KEY: &str = "artist-sections";
const BESIDE_KEY: &str = "artist-songs-and-albums";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ArtistSection {
    TopSongs,
    Albums,
    Singles,
    SimilarArtists,
    Biography,
}

impl ArtistSection {
    const fn heading(self) -> &'static str {
        match self {
            Self::TopSongs => TOP_SONGS_HEADING,
            Self::Albums => ALBUMS_HEADING,
            Self::Singles => SINGLES_HEADING,
            Self::SimilarArtists => SIMILAR_ARTISTS_HEADING,
            Self::Biography => BIOGRAPHY_HEADING,
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::TopSongs => "artist-section-top-songs",
            Self::Albums => "artist-section-albums",
            Self::Singles => "artist-section-singles",
            Self::SimilarArtists => "artist-section-similar-artists",
            Self::Biography => "artist-section-biography",
        }
    }

    const fn covers(self) -> Option<&'static str> {
        match self {
            Self::Albums => Some(covers::ALBUMS_AREA),
            Self::Singles => Some(covers::SINGLES_AREA),
            Self::SimilarArtists => Some(covers::SIMILAR_AREA),
            Self::TopSongs | Self::Biography => None,
        }
    }
}

struct Section<'a> {
    browser: &'a Browser,
    cx: &'a Cx<Shell>,
    theme: &'a ActiveTheme,
    page: &'a ArtistPage,
    detail: &'a ArtistDetail,
}

pub(super) fn render(
    browser: &Browser,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    page: &ArtistPage,
    detail: &ArtistDetail,
    room: f32,
) -> El {
    let section = Section {
        browser,
        cx,
        theme,
        page,
        detail,
    };
    let shown = page.sections(detail);
    let tile = album_grid_layout(room + 2.0 * super::PAGE_PADDING).1;
    let sections: Vec<El> = if beside(&shown, detail, room) {
        let songs = (room - BESIDE_GAP) * BESIDE_SHARE;
        let albums = room - BESIDE_GAP - songs;
        let tile_beside = (albums - COLUMN_GAP * (BESIDE_COLUMNS - 1.0)) / BESIDE_COLUMNS;
        let pair = row()
            .key(BESIDE_KEY)
            .w_full()
            .items_start()
            .gap(BESIDE_GAP)
            .motion(Spring::NONE)
            .child(
                section
                    .render(ArtistSection::TopSongs, RowWidth::Narrow, tile)
                    .w(songs)
                    .shrink_by(0.0),
            )
            .child(
                section
                    .render(ArtistSection::Albums, RowWidth::Narrow, tile_beside)
                    .grow(1.0)
                    .min_w(0.0),
            );
        std::iter::once(pair)
            .chain(
                shown
                    .into_iter()
                    .filter(|shown| {
                        !matches!(shown, ArtistSection::TopSongs | ArtistSection::Albums)
                    })
                    .map(|shown| section.render(shown, RowWidth::Wide, tile)),
            )
            .collect()
    } else {
        let width = if room < LEAST_WIDE_ROWS {
            RowWidth::Narrow
        } else {
            RowWidth::Wide
        };
        shown
            .into_iter()
            .map(|shown| section.render(shown, width, tile))
            .collect()
    };
    col()
        .key(SECTIONS_KEY)
        .w_full()
        .gap(SECTION_GAP)
        .motion(Spring::NONE)
        .children(sections)
}

fn beside(shown: &[ArtistSection], detail: &ArtistDetail, room: f32) -> bool {
    let albums = detail
        .albums
        .iter()
        .filter(|album| !album.is_short())
        .count();
    room >= LEAST_ROOM_BESIDE
        && shown.contains(&ArtistSection::TopSongs)
        && (1..=BESIDE_ALBUMS).contains(&albums)
}

impl Section<'_> {
    fn render(&self, section: ArtistSection, rows: RowWidth, tile: f32) -> El {
        let page = self.page;
        let palette = &self.theme.palette;
        let scale = self.cx.env().scale;
        let similar = &page.info.similar_artists;
        let (body, revision) = match section {
            ArtistSection::TopSongs if page.top_songs_expected => (
                status_text(TOP_SONGS_LOADING_LABEL, palette, scale).h(ROW_HEIGHT * EXPECTED_ROWS),
                page.detail_revision,
            ),
            ArtistSection::TopSongs => (
                page.top_songs.render_rows(self.cx, self.theme, rows),
                page.detail_revision,
            ),
            ArtistSection::Albums => (
                self.releases(ALBUM_TILE_PREFIX, AlbumSubtitle::YearAndSongs, false, tile),
                page.detail_revision,
            ),
            ArtistSection::Singles => (
                self.releases(SINGLE_TILE_PREFIX, AlbumSubtitle::Year, true, tile),
                page.detail_revision,
            ),
            ArtistSection::SimilarArtists => {
                (self.similar_artists(similar, tile), page.info_revision)
            }
            ArtistSection::Biography => (
                biography(
                    page.info.biography.as_deref().unwrap_or_default(),
                    palette,
                    scale,
                ),
                page.info_revision,
            ),
        };
        let area = section.covers();
        let body = match area {
            Some(name) => covers::show(body, name, page.id, self.cover_ids(section), revision),
            None => body,
        };
        let action = (section == ArtistSection::TopSongs)
            .then(|| self.top_songs_toggle())
            .flatten();
        let element =
            page_section_with(section.heading(), action, body, palette, scale).key(section.key());
        let owner = page.id;
        match area {
            Some(name) => {
                element.on_unmount(move |shell: &mut Shell, _| covers::hide(shell, name, owner))
            }
            None => element,
        }
    }

    fn cover_ids(&self, section: ArtistSection) -> HashSet<CoverArtId> {
        let of_albums = |short: bool| {
            self.detail
                .albums
                .iter()
                .filter(|album| album.is_short() == short)
                .filter_map(|album| album.cover_art.clone())
                .collect()
        };
        match section {
            ArtistSection::Albums => of_albums(false),
            ArtistSection::Singles => of_albums(true),
            ArtistSection::SimilarArtists => self
                .page
                .info
                .similar_artists
                .iter()
                .filter_map(|artist| artist.cover_art.clone())
                .collect(),
            ArtistSection::TopSongs | ArtistSection::Biography => HashSet::new(),
        }
    }

    fn top_songs_toggle(&self) -> Option<El> {
        if self.page.top_songs.tracks().len() <= FEW_TOP_SONGS {
            return None;
        }
        let (label, next) = match self.page.top_songs_shown {
            TopSongsShown::Few => (SHOW_ALL_LABEL, TopSongsShown::All),
            TopSongsShown::All => (SHOW_LESS_LABEL, TopSongsShown::Few),
        };
        let (owner, page) = (self.browser.id, self.page.id);
        let palette = &self.theme.palette;
        Some(
            row()
                .key(TOP_SONGS_TOGGLE_ID)
                .shrink_by(0.0)
                .cursor(Cursor::Pointer)
                .motion(Spring::NONE)
                .hover_group_pointer()
                .focusable(false)
                .role("button")
                .label(label)
                .on_press(move |shell: &mut Shell, _: &mut Tx| {
                    shell.show_top_songs(owner, page, next);
                })
                .child(
                    text(label)
                        .font(gpui_text_style(
                            TOGGLE_SIZE,
                            TEXT_WEIGHT,
                            self.cx.env().scale,
                        ))
                        .color(palette.muted_text.into())
                        .group_color(palette.text.into()),
                ),
        )
    }

    fn style(&self) -> TileStyle {
        TileStyle {
            palette: self.theme.palette,
            scale: self.cx.env().scale,
            reduced_motion: self.cx.is_reduced_motion(),
        }
    }

    fn releases(
        &self,
        prefix: &'static str,
        subtitle: AlbumSubtitle,
        short: bool,
        width: f32,
    ) -> El {
        let style = self.style();
        let albums = self
            .detail
            .albums
            .iter()
            .filter(|album| album.is_short() == short);
        tiles_row(albums.enumerate().map(|(position, album)| {
            self.release(prefix, subtitle, position, album, width, &style)
        }))
    }

    fn release(
        &self,
        prefix: &'static str,
        subtitle: AlbumSubtitle,
        position: usize,
        album: &Album,
        width: f32,
        style: &TileStyle,
    ) -> El {
        let cover = album
            .cover_art
            .as_ref()
            .and_then(|id| self.browser.covers.image(id));
        let id = album.id.clone();
        let target = MenuTarget::Album(Box::new(album.clone()));
        let page: PageId = self.page.id;
        let flight = CoverFlight::new(page, prefix, position, album);
        let flight_key = flight.key.clone();
        Tile {
            flight: Some(&flight_key),
            ..Tile::album(album, subtitle, cover)
        }
        .render(width, style, move |shell: &mut Shell, _| {
            shell.open_album_from_cover(id.clone(), flight.clone());
        })
        .key(format!("{prefix}-{position}"))
        .on_secondary_press(move |shell: &mut Shell, point, tx| {
            shell.open_action_menu(target.clone(), (point.x, point.y), tx);
        })
    }

    fn similar_artists(&self, artists: &[Artist], width: f32) -> El {
        let style = self.style();
        tiles_row(artists.iter().enumerate().map(|(position, artist)| {
            let cover = artist
                .cover_art
                .as_ref()
                .and_then(|id| self.browser.covers.image(id));
            let id = artist.id.clone();
            Tile::artist(artist, cover)
                .render(width, &style, move |shell: &mut Shell, _| {
                    shell.open_artist(id.clone());
                })
                .key(format!("{SIMILAR_TILE_PREFIX}-{position}"))
        }))
    }
}

fn biography(biography: &str, palette: &Palette, scale: f32) -> El {
    text(biography.to_owned())
        .w_full()
        .max_w(BIOGRAPHY_MAX_WIDTH)
        .wrap()
        .motion(Spring::NONE)
        .font(gpui_text_style(BIOGRAPHY_SIZE, TEXT_WEIGHT, scale))
        .color(palette.muted_text.into())
}

fn tiles_row(tiles: impl Iterator<Item = El>) -> El {
    row()
        .w_full()
        .flex_wrap()
        .gap(COLUMN_GAP)
        .motion(Spring::NONE)
        .children(tiles)
}
