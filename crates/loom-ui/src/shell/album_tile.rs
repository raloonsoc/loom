use std::borrow::Cow;

use loom_domain::{Album, Artist};
use rune::{Cursor, El, Image, Spring, SurfaceFit, Tx, col, icon, row};

use super::cover_flight::flying;
use crate::theme::gpui_text_style;
use crate::visual::truncated_text;
use crate::visual::{hover_card_with_motion, surface_press};
use crate::{IconName, Palette};

pub(super) const PAGE_PADDING: f32 = 40.0;
pub(super) const COLUMN_GAP: f32 = 20.0;
pub(super) const ROW_GAP: f32 = 24.0;
const MIN_TILE_WIDTH: f32 = 160.0;
const MAX_COLUMNS: u16 = 24;
const CARD_TEXT_GAP: f32 = 2.0;
const COVER_TEXT_GAP: f32 = 8.0;
const COVER_RADIUS: f32 = 8.0;
const CARD_PADDING: f32 = 6.0;
const CARD_BORDER: f32 = 1.0;
const CARD_RADIUS: f32 = 12.0;
const CARD_INSET: f32 = CARD_PADDING + CARD_BORDER;
const PLACEHOLDER_ICON_SIZE: f32 = 32.0;
const NAME_SIZE: f32 = 14.0;
const SUBTITLE_SIZE: f32 = 13.0;
const TEXT_WEIGHT: f32 = 400.0;
const DETAIL_SEPARATOR: &str = " · ";
const SONG_SINGULAR: &str = "song";
const SONG_PLURAL: &str = "songs";
pub(super) const PLAYING_MARK_GAP: f32 = 6.0;

pub(super) fn grid_layout(page_width: f32, min_card_width: f32) -> (u16, f32) {
    let available = page_width - 2.0 * PAGE_PADDING;
    let columns = (1..=MAX_COLUMNS)
        .rev()
        .find(|&columns| {
            f32::from(columns) * min_card_width + f32::from(columns - 1) * COLUMN_GAP <= available
        })
        .unwrap_or(1);
    let gaps = f32::from(columns - 1) * COLUMN_GAP;
    let card_width = ((available - gaps) / f32::from(columns)).max(min_card_width);
    (columns, card_width)
}

#[must_use]
pub fn tile_width(page_width: f32) -> f32 {
    album_grid_layout(page_width).1
}

pub(super) fn album_grid_layout(page_width: f32) -> (u16, f32) {
    grid_layout(page_width, MIN_TILE_WIDTH)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlbumSubtitle {
    Artist,
    Year,
    YearAndSongs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileShape {
    Square,
    Round,
}

pub struct Tile<'a> {
    pub name: &'a str,
    pub subtitle: Cow<'a, str>,
    pub cover: Option<&'a Image>,
    pub placeholder: IconName,
    pub shape: TileShape,
    pub flight: Option<&'a str>,
}

impl<'a> Tile<'a> {
    #[must_use]
    pub fn album(album: &'a Album, subtitle: AlbumSubtitle, cover: Option<&'a Image>) -> Self {
        Self {
            name: &album.name,
            subtitle: match subtitle {
                AlbumSubtitle::Artist => {
                    Cow::Borrowed(album.artists.display.as_deref().unwrap_or_default())
                }
                AlbumSubtitle::Year => album
                    .year
                    .map_or(Cow::Borrowed(""), |year| Cow::Owned(year.to_string())),
                AlbumSubtitle::YearAndSongs => Cow::Owned(year_and_songs(album)),
            },
            cover,
            placeholder: IconName::Album,
            shape: TileShape::Square,
            flight: None,
        }
    }

    #[must_use]
    pub fn artist(artist: &'a Artist, cover: Option<&'a Image>) -> Self {
        Self {
            name: &artist.name,
            subtitle: match artist.album_count {
                None | Some(0) => Cow::Borrowed(""),
                Some(1) => Cow::Borrowed("1 album"),
                Some(count) => Cow::Owned(format!("{count} albums")),
            },
            cover,
            placeholder: IconName::Artist,
            shape: TileShape::Round,
            flight: None,
        }
    }

    #[must_use]
    pub fn render<S: 'static>(
        self,
        width: f32,
        style: &TileStyle,
        on_press: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let subtitle = style.subtitle(&self.subtitle);
        self.render_with_subtitle(width, style, subtitle)
            .on_press(on_press)
            .focusable(false)
    }

    pub(super) fn render_with_subtitle(self, width: f32, style: &TileStyle, subtitle: El) -> El {
        let title = style.name(self.name);
        self.render_card(width, style, title, subtitle, None)
    }

    pub(super) fn render_album_card(
        self,
        width: f32,
        style: &TileStyle,
        subtitle: El,
        mark: Option<El>,
        cover_overlay: Option<El>,
    ) -> El {
        let title = row()
            .w_full()
            .min_w(0.0)
            .items_center()
            .gap(PLAYING_MARK_GAP)
            .children(mark)
            .child(style.name(self.name));
        self.render_card(width, style, title, subtitle, cover_overlay)
    }

    fn render_card(
        self,
        width: f32,
        style: &TileStyle,
        title: El,
        subtitle: El,
        cover_overlay: Option<El>,
    ) -> El {
        let cover_size = width - 2.0 * CARD_INSET;
        let cover = render_cover_with_overlay(
            self.cover,
            self.placeholder,
            cover_size,
            self.shape,
            &style.palette,
            cover_overlay,
        );
        let cover = cover.key("card-cover").mb(COVER_TEXT_GAP);
        let cover = match self.flight {
            Some(flight) => flying(cover, flight),
            None => cover,
        };
        let card = col()
            .size(width, style.height(width))
            .shrink_by(0.0)
            .padding(CARD_PADDING)
            .gap(CARD_TEXT_GAP)
            .radius(CARD_RADIUS)
            .cursor(Cursor::Pointer)
            .child(cover)
            .child(title)
            .child(subtitle);
        let (tint, edge) = match style.palette.contrast.theme() {
            Some(theme) => (theme.window, theme.highlight),
            None => (style.palette.text, style.palette.glass_edge),
        };
        hover_card_with_motion(
            surface_press(card),
            CARD_BORDER,
            tint,
            edge,
            style.reduced_motion,
        )
    }
}

fn year_and_songs(album: &Album) -> String {
    let songs = album.track_count.filter(|&count| count > 0).map(|count| {
        let noun = if count == 1 {
            SONG_SINGULAR
        } else {
            SONG_PLURAL
        };
        format!("{count} {noun}")
    });
    album
        .year
        .map(|year| year.to_string())
        .into_iter()
        .chain(songs)
        .collect::<Vec<_>>()
        .join(DETAIL_SEPARATOR)
}

#[derive(Clone, Copy)]
pub struct TileStyle {
    pub palette: Palette,
    pub scale: f32,
    pub reduced_motion: bool,
}

impl TileStyle {
    pub(super) fn height(&self, width: f32) -> f32 {
        width
            + COVER_TEXT_GAP
            + 2.0 * CARD_TEXT_GAP
            + gpui_text_style(NAME_SIZE, TEXT_WEIGHT, self.scale).line_px()
            + gpui_text_style(SUBTITLE_SIZE, TEXT_WEIGHT, self.scale).line_px()
    }

    pub(super) fn name(&self, name: &str) -> El {
        truncated_text(name)
            .motion(Spring::NONE)
            .font(gpui_text_style(NAME_SIZE, TEXT_WEIGHT, self.scale))
            .color(self.palette.text.into())
    }

    pub(super) fn subtitle(&self, subtitle: &str) -> El {
        truncated_text(subtitle)
            .motion(Spring::NONE)
            .font(gpui_text_style(SUBTITLE_SIZE, TEXT_WEIGHT, self.scale))
            .color(self.palette.muted_text.into())
    }
}

#[must_use]
pub fn render_cover(
    cover: Option<&Image>,
    placeholder: IconName,
    size: f32,
    shape: TileShape,
    palette: &Palette,
) -> El {
    render_cover_with_overlay(cover, placeholder, size, shape, palette, None)
}

fn render_cover_with_overlay(
    cover: Option<&Image>,
    placeholder: IconName,
    size: f32,
    shape: TileShape,
    palette: &Palette,
    overlay: Option<El>,
) -> El {
    let radius = match shape {
        TileShape::Square => COVER_RADIUS,
        TileShape::Round => size / 2.0,
    };
    let frame = row()
        .size(size, size)
        .shrink_by(0.0)
        .center()
        .motion(Spring::NONE)
        .radius(radius)
        .fill(palette.icon_surface.into());
    let frame = match cover {
        Some(image) => frame.pixels_fit(image.pixels(), SurfaceFit::Fill),
        None => frame.child(
            icon(placeholder.icon(), PLACEHOLDER_ICON_SIZE).color(palette.muted_text.into()),
        ),
    };
    frame.children(overlay)
}

#[cfg(test)]
mod tests {
    use super::grid_layout;

    const BESIDE_THE_PAGE: f32 = 232.0;

    #[test]
    fn grid_matches_gpui_at_the_minimum_and_column_boundaries() {
        for (window, expected) in [
            (400.0, (1, 160.0)),
            (651.0, (1, 339.0)),
            (652.0, (2, 160.0)),
            (831.0, (2, 249.5)),
            (832.0, (3, 160.0)),
            (1280.0, (5, 177.6)),
            (4611.0, (23, 3859.0 / 23.0)),
            (4612.0, (24, 160.0)),
            (4792.0, (24, 167.5)),
        ] {
            let layout = grid_layout(window - BESIDE_THE_PAGE, 160.0);

            assert_eq!(layout, expected, "{window} points");
        }
    }
}
