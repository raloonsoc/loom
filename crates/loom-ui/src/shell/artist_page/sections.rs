use std::collections::HashSet;

use loom_domain::{Album, Artist, ArtistDetail, ArtistId, CoverArtId, Favorite};
use loom_subsonic::StarTarget;
use rune::{Cursor, Cx, El, Spring, Tx, col, icon, row, text};

use super::{
    ALBUM_TILE_PREFIX, ARTIST_HEART_ID, ArtistPage, SIMILAR_TILE_PREFIX, START_MIX_ID,
    START_MIX_LABEL,
};
use crate::shell::Shell;
use crate::shell::action_menu::MenuTarget;
use crate::shell::album_tile::{
    AlbumSubtitle, COLUMN_GAP, Tile, TileShape, TileStyle, album_grid_layout, render_cover,
};
use crate::shell::annotation_sync::favorite_label;
use crate::shell::cover_flight::CoverFlight;
use crate::shell::library::PageId;
use crate::theme::{FOCUS_RING_WIDTH, gpui_text_style};
use crate::visual::button_press;
use crate::{
    ActiveTheme, Browser, CoverArea, IconName, Palette, Rgba, header_button, page_section,
};

const BIOGRAPHY_HEADING: &str = "About";
const TOP_SONGS_HEADING: &str = "Top songs";
const ALBUMS_HEADING: &str = "Albums";
const SIMILAR_ARTISTS_HEADING: &str = "Similar artists";
const HEADER_GAP: f32 = 24.0;
const HEADER_BOTTOM: f32 = 32.0;
const HEADER_TEXT_GAP: f32 = 4.0;
const ACTIONS_TOP: f32 = 12.0;
const ACTIONS_GAP: f32 = 8.0;
const PORTRAIT_SIZE: f32 = 160.0;
const NAME_SIZE: f32 = 40.0;
const NAME_WEIGHT: f32 = 700.0;
const SUMMARY_SIZE: f32 = 14.0;
const TEXT_WEIGHT: f32 = 400.0;
const SECTION_GAP: f32 = 40.0;
const BIOGRAPHY_SIZE: f32 = 14.0;
const BIOGRAPHY_MAX_WIDTH: f32 = 720.0;
const ALBUM_SINGULAR: &str = "album";
const ALBUM_PLURAL: &str = "albums";
pub(super) const ARTIST_PORTRAIT_AREA: &str = "artist-portrait";
pub(super) const ALBUMS_COVERS_AREA: &str = "artist-page-albums";
pub(super) const SIMILAR_COVERS_AREA: &str = "artist-page-similar";
const HEART_SIZE: f32 = 32.0;
const HEART_RADIUS: f32 = 6.0;
const HEART_BORDER: f32 = 1.0;
const HEART_ICON_SIZE: f32 = 16.0;
const HEART_HOVER_SHARE: f32 = 0.5;
const HEART_ACTIVE_SHARE: f32 = 0.7;
const DETAIL_KEY: &str = "artist-detail";
const SECTIONS_KEY: &str = "artist-sections";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ArtistSection {
    Biography,
    TopSongs,
    Albums,
    SimilarArtists,
}

impl ArtistSection {
    const fn heading(self) -> &'static str {
        match self {
            Self::Biography => BIOGRAPHY_HEADING,
            Self::TopSongs => TOP_SONGS_HEADING,
            Self::Albums => ALBUMS_HEADING,
            Self::SimilarArtists => SIMILAR_ARTISTS_HEADING,
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::Biography => "artist-section-biography",
            Self::TopSongs => "artist-section-top-songs",
            Self::Albums => "artist-section-albums",
            Self::SimilarArtists => "artist-section-similar-artists",
        }
    }
}

pub(super) fn render_detail(
    shell: &Shell,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    page: &ArtistPage,
    detail: &ArtistDetail,
) -> El {
    let Some(browser) = shell.browser() else {
        return rune::el();
    };
    let width = album_grid_layout(shell.page_width(cx)).1;
    let sections = page
        .sections(detail)
        .into_iter()
        .map(|section| render_section(browser, cx, theme, page, section, detail, width))
        .collect::<Vec<_>>();
    col()
        .key(DETAIL_KEY)
        .w_full()
        .motion(Spring::NONE)
        .child(render_header(shell, browser, cx, theme, page, detail))
        .child(
            col()
                .key(SECTIONS_KEY)
                .w_full()
                .gap(SECTION_GAP)
                .motion(Spring::NONE)
                .children(sections),
        )
}

fn render_header(
    shell: &Shell,
    browser: &Browser,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    page: &ArtistPage,
    detail: &ArtistDetail,
) -> El {
    let palette = &theme.palette;
    let scale = cx.env().scale;
    let portrait = detail
        .artist
        .cover_art
        .as_ref()
        .and_then(|id| browser.covers.image(id));
    let cover = render_cover(
        portrait,
        IconName::Artist,
        PORTRAIT_SIZE,
        TileShape::Round,
        palette,
    );
    let cover = show_covers(
        cover,
        ARTIST_PORTRAIT_AREA,
        page.id,
        detail.artist.cover_art.iter().cloned().collect(),
        page.detail_revision,
    );
    let count = detail.albums.len();
    let noun = if count == 1 {
        ALBUM_SINGULAR
    } else {
        ALBUM_PLURAL
    };
    let favorite = shell.favorite_for(
        &StarTarget::Artist(detail.artist.id.clone()),
        detail.artist.favorite,
    );
    row()
        .w_full()
        .items_center()
        .gap(HEADER_GAP)
        .pb(HEADER_BOTTOM)
        .motion(Spring::NONE)
        .child(cover)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(HEADER_TEXT_GAP)
                .child(
                    text(detail.artist.name.clone())
                        .w_full()
                        .wrap()
                        .font(gpui_text_style(NAME_SIZE, NAME_WEIGHT, scale))
                        .color(palette.text.into()),
                )
                .child(
                    text(format!("{count} {noun}"))
                        .w_full()
                        .wrap()
                        .font(gpui_text_style(SUMMARY_SIZE, TEXT_WEIGHT, scale))
                        .color(palette.muted_text.into()),
                )
                .child(render_actions(cx, theme, &detail.artist.id, favorite)),
        )
}

fn render_actions(
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    artist: &ArtistId,
    favorite: Favorite,
) -> El {
    let mix_artist = artist.clone();
    row()
        .pt(ACTIONS_TOP)
        .items_center()
        .gap(ACTIONS_GAP)
        .motion(Spring::NONE)
        .child(heart_button(theme, favorite, artist.clone()))
        .child(header_button(
            START_MIX_ID,
            IconName::Shuffle,
            START_MIX_LABEL,
            &theme.palette,
            cx,
            move |shell: &mut Shell, _: &mut Tx| shell.start_artist_mix(mix_artist.clone()),
        ))
}

fn heart_button(theme: &ActiveTheme, favorite: Favorite, artist: ArtistId) -> El {
    let colors = theme.input_colors();
    let hover = Rgba {
        a: colors.border.a * HEART_HOVER_SHARE,
        ..colors.border
    };
    let active = Rgba {
        a: colors.border.a * HEART_ACTIVE_SHARE,
        ..colors.border
    };
    let glyph = match favorite {
        Favorite::Starred => IconName::HeartFilled,
        Favorite::Unstarred => IconName::Heart,
    };
    let button = row()
        .key(ARTIST_HEART_ID)
        .size(HEART_SIZE, HEART_SIZE)
        .shrink_by(0.0)
        .center()
        .radius(HEART_RADIUS)
        .fill(colors.background.into())
        .hover_fill(hover.into())
        .press_fill(active.into())
        .border_layout()
        .border(HEART_BORDER, colors.border.into())
        .cursor(Cursor::Default)
        .motion(Spring::NONE)
        .focusable(true)
        .keyboard_focus_only()
        .preserve_focus_on_press(true)
        .tab_always(true)
        .press_on_return()
        .focus_ring(FOCUS_RING_WIDTH, 0.0, theme.focus_ring().into())
        .role("button")
        .label(favorite_label(favorite))
        .help(favorite_label(favorite))
        .on_press(move |shell: &mut Shell, _: &mut Tx| {
            shell.toggle_artist_favorite(artist.clone());
        })
        .child(icon(glyph.icon(), HEART_ICON_SIZE).color(colors.foreground.into()));
    button_press(button)
}

fn render_section(
    browser: &Browser,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    page: &ArtistPage,
    section: ArtistSection,
    detail: &ArtistDetail,
    width: f32,
) -> El {
    let palette = &theme.palette;
    let scale = cx.env().scale;
    let body = match section {
        ArtistSection::Biography => biography(
            page.info.biography.as_deref().unwrap_or_default(),
            palette,
            scale,
        ),
        ArtistSection::TopSongs => page.top_songs.render(cx, theme),
        ArtistSection::Albums => album_tiles(browser, cx, theme, page.id, &detail.albums, width),
        ArtistSection::SimilarArtists => {
            similar_artists(browser, cx, theme, &page.info.similar_artists, width)
        }
    };
    let body = match section {
        ArtistSection::Albums => show_covers(
            body,
            ALBUMS_COVERS_AREA,
            page.id,
            detail
                .albums
                .iter()
                .filter_map(|album| album.cover_art.clone())
                .collect(),
            page.detail_revision,
        ),
        ArtistSection::SimilarArtists => show_covers(
            body,
            SIMILAR_COVERS_AREA,
            page.id,
            page.info
                .similar_artists
                .iter()
                .filter_map(|artist| artist.cover_art.clone())
                .collect(),
            page.info_revision,
        ),
        ArtistSection::Biography | ArtistSection::TopSongs => body,
    };
    let section_el = page_section(section.heading(), body, palette, scale).key(section.key());
    let owner = page.id;
    match section {
        ArtistSection::Albums => section_el.on_unmount(move |shell: &mut Shell, _| {
            hide_covers(shell, ALBUMS_COVERS_AREA, owner);
        }),
        ArtistSection::SimilarArtists => section_el.on_unmount(move |shell: &mut Shell, _| {
            hide_covers(shell, SIMILAR_COVERS_AREA, owner);
        }),
        ArtistSection::Biography | ArtistSection::TopSongs => section_el,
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

fn album_tiles(
    browser: &Browser,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    page: PageId,
    albums: &[Album],
    width: f32,
) -> El {
    let style = tile_style(cx, theme);
    let tiles = albums.iter().enumerate().map(|(position, album)| {
        let cover = album
            .cover_art
            .as_ref()
            .and_then(|id| browser.covers.image(id));
        let id = album.id.clone();
        let target = MenuTarget::Album(Box::new(album.clone()));
        let flight = CoverFlight::new(page, ALBUM_TILE_PREFIX, position, album);
        let flight_key = flight.key.clone();
        Tile {
            flight: Some(&flight_key),
            ..Tile::album(album, AlbumSubtitle::Year, cover)
        }
        .render(width, &style, move |shell: &mut Shell, _| {
            shell.open_album_from_cover(id.clone(), flight.clone());
        })
        .key(format!("{ALBUM_TILE_PREFIX}-{position}"))
        .on_secondary_press(move |shell: &mut Shell, point, tx| {
            shell.open_action_menu(target.clone(), (point.x, point.y), tx);
        })
    });
    tiles_row(tiles)
}

fn similar_artists(
    browser: &Browser,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    artists: &[Artist],
    width: f32,
) -> El {
    let style = tile_style(cx, theme);
    let tiles = artists.iter().enumerate().map(|(position, artist)| {
        let cover = artist
            .cover_art
            .as_ref()
            .and_then(|id| browser.covers.image(id));
        let id = artist.id.clone();
        Tile::artist(artist, cover)
            .render(width, &style, move |shell: &mut Shell, _| {
                shell.open_artist(id.clone());
            })
            .key(format!("{SIMILAR_TILE_PREFIX}-{position}"))
    });
    tiles_row(tiles)
}

fn tiles_row(tiles: impl Iterator<Item = El>) -> El {
    row()
        .w_full()
        .flex_wrap()
        .gap(COLUMN_GAP)
        .motion(Spring::NONE)
        .children(tiles)
}

fn tile_style(cx: &Cx<Shell>, theme: &ActiveTheme) -> TileStyle {
    TileStyle {
        palette: theme.palette,
        scale: cx.env().scale,
        reduced_motion: cx.is_reduced_motion(),
    }
}

fn show_covers(
    el: El,
    name: &'static str,
    page: PageId,
    ids: HashSet<CoverArtId>,
    revision: u64,
) -> El {
    el.key(format!("{name}-{revision}"))
        .on_mount(move |shell: &mut Shell, _| {
            if shell.shown_page_id() != Some(page) {
                return;
            }
            let Some(browser) = shell.browser_mut() else {
                return;
            };
            let area = CoverArea::owned(name, page.value());
            if ids.is_empty() {
                browser.covers.hide(area);
            } else {
                browser.covers.show(area, ids.clone());
            }
        })
}

fn hide_covers(shell: &mut Shell, name: &'static str, page: PageId) {
    if let Some(browser) = shell.browser_mut() {
        browser.covers.hide(CoverArea::owned(name, page.value()));
    }
}
