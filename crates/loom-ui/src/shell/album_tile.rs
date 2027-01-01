use std::borrow::Cow;

use loom_domain::{Album, AlbumId, Artist};
use rune::{Color, Cursor, El, Image, Spring, SurfaceFit, TextStyle, Tx, col, el, icon, row};

use super::cover_flight::flying;
use super::cover_marks::play_button;
use crate::theme::gpui_scaled_text_style;
use crate::visual::{hover_motion, surface_press, truncated_text};
use crate::{IconName, Palette};

pub(super) const PAGE_PADDING: f32 = 40.0;
pub(super) const COLUMN_GAP: f32 = 20.0;
pub(super) const ROW_GAP: f32 = 22.0;
const MIN_TILE_WIDTH: f32 = 160.0;
const MAX_COLUMNS: u16 = 24;
const COVER_TEXT_GAP: f32 = 9.0;
const COVER_RADIUS: f32 = 16.0;
pub(super) const THUMB_RADIUS: f32 = 10.0;
const HOVERED_OPACITY: f32 = 0.88;
const HOVER_BORDER: f32 = 2.0;
const PLACEHOLDER_ICON_SIZE: f32 = 32.0;
const NAME_SIZE: f32 = 14.0;
const SUBTITLE_SIZE: f32 = 13.0;
const NAME_LINE: f32 = 1.43;
const SUBTITLE_LINE: f32 = 1.39;
const NAME_WEIGHT: f32 = 600.0;
const SUBTITLE_WEIGHT: f32 = 400.0;
const COVER_KEY: &str = "card-cover";
const DETAIL_SEPARATOR: &str = " · ";
const SONG_SINGULAR: &str = "song";
const SONG_PLURAL: &str = "songs";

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

impl TileShape {
    fn radius(self, size: f32, square: f32) -> f32 {
        match self {
            Self::Square => square,
            Self::Round => size / 2.0,
        }
    }
}

pub struct Tile<'a> {
    pub name: &'a str,
    pub subtitle: Cow<'a, str>,
    pub cover: Option<&'a Image>,
    pub placeholder: IconName,
    pub shape: TileShape,
    pub flight: Option<&'a str>,
    pub play: Option<&'a AlbumId>,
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
            play: Some(&album.id),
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
            play: None,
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
        self.render_card(width, style, subtitle, None)
            .on_press(on_press)
            .focusable(false)
    }

    pub(super) fn render_card(
        self,
        width: f32,
        style: &TileStyle,
        subtitle: El,
        marks: Option<[El; 2]>,
    ) -> El {
        let palette = &style.palette;
        let motion = hover_motion(style.reduced_motion);
        let cover = render_cover(self.cover, self.placeholder, width, self.shape, palette)
            .key(COVER_KEY)
            .radius(self.shape.radius(width, COVER_RADIUS));
        let cover = match palette.contrast.theme() {
            Some(theme) => cover
                .border(HOVER_BORDER, Color::TRANSPARENT)
                .group_border(theme.highlight.into()),
            None => cover
                .group_opacity(1.0, HOVERED_OPACITY)
                .hover_motion(motion, motion),
        };
        let cover = match self.flight {
            Some(flight) => flying(cover, flight),
            None => cover,
        };
        let play = match (&marks, self.play) {
            (None, Some(album)) => {
                Some(play_button(album, self.name, palette).hover_motion(motion, motion))
            }
            _ => None,
        };
        let framed = el()
            .size(width, width)
            .shrink_by(0.0)
            .mb(COVER_TEXT_GAP)
            .child(cover)
            .children(marks.into_iter().flatten())
            .children(play);
        surface_press(
            col()
                .size(width, style.height(width))
                .shrink_by(0.0)
                .motion(Spring::NONE)
                .cursor(Cursor::Pointer)
                .hover_group_pointer()
                .child(framed)
                .child(style.name(self.name))
                .child(subtitle),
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
        width + COVER_TEXT_GAP + self.name_style().line_px() + self.subtitle_style().line_px()
    }

    fn name_style(&self) -> TextStyle {
        gpui_scaled_text_style(NAME_SIZE, NAME_WEIGHT, NAME_LINE, self.scale)
    }

    fn subtitle_style(&self) -> TextStyle {
        gpui_scaled_text_style(SUBTITLE_SIZE, SUBTITLE_WEIGHT, SUBTITLE_LINE, self.scale)
    }

    pub(super) fn name(&self, name: &str) -> El {
        truncated_text(name)
            .motion(Spring::NONE)
            .font(self.name_style())
            .color(self.palette.text.into())
    }

    pub(super) fn subtitle(&self, subtitle: &str) -> El {
        truncated_text(subtitle)
            .motion(Spring::NONE)
            .font(self.subtitle_style())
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
    let frame = row()
        .size(size, size)
        .shrink_by(0.0)
        .center()
        .motion(Spring::NONE)
        .radius(shape.radius(size, THUMB_RADIUS));
    let hides_what_is_behind = cover.is_some_and(|image| image.pixels().is_opaque());
    let frame = if hides_what_is_behind {
        frame
    } else {
        frame.fill(palette.icon_surface.into())
    };
    match cover {
        Some(image) => frame.pixels_fit(image.pixels(), SurfaceFit::Fill),
        None => frame.child(
            icon(placeholder.icon(), PLACEHOLDER_ICON_SIZE).color(palette.muted_text.into()),
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rune::image::encode_png_rgba8;
    use rune::{App, AppSpec, Env, Image, ImageCache, PaintCommand};

    use super::{TileShape, grid_layout, render_cover};
    use crate::cover_cache::format::decode;
    use crate::{DARK, IconName};

    const BESIDE_THE_PAGE: f32 = 232.0;
    const COVER_SIZE: f32 = 100.0;
    const OPAQUE: u8 = 255;
    const SEE_THROUGH: u8 = 128;

    fn cover(alpha: u8) -> Image {
        let png = encode_png_rgba8(1, 1, &[20, 120, 200, alpha]).unwrap_or_default();
        let images = ImageCache::new(Arc::new(|| {}));
        let Some(cover) = decode(&images, Arc::from(png)) else {
            unreachable!("the test cover decodes");
        };
        cover
    }

    fn paints_a_backing(cover: Option<Image>) -> bool {
        let size = (COVER_SIZE, COVER_SIZE);
        let mut runtime = App::new(AppSpec::without_init("cover", size, |cover, _| {
            let cover: &Option<Image> = cover;
            render_cover(
                cover.as_ref(),
                IconName::Album,
                COVER_SIZE,
                TileShape::Square,
                &DARK,
            )
            .key("cover")
        }))
        .with_state(cover)
        .headless_runtime(size, Env::default());
        runtime.frame(0.0);
        runtime
            .frame_snapshot(0.0)
            .snapshot
            .commands
            .iter()
            .any(|command| {
                matches!(command, PaintCommand::Fill { key: Some(key), .. } if &**key == "cover")
            })
    }

    #[test]
    fn a_cover_paints_what_is_behind_it_only_when_it_can_be_seen() {
        assert!(paints_a_backing(None));
        assert!(paints_a_backing(Some(cover(SEE_THROUGH))));
        assert!(!paints_a_backing(Some(cover(OPAQUE))));
    }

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
