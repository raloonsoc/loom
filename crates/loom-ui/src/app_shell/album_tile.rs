use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, ElementId, Entity, EventEmitter, Image,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ObjectFit, ParentElement, Pixels,
    SharedString, StatefulInteractiveElement, Styled, StyledImage, TestSupportExt, Window, div,
    img, px, svg,
};
use loom_domain::{Album, Artist, ArtistId};

use super::action_menu::{ActionMenu, MenuTarget};
use super::album_grid::OpenAlbum;
use super::cover_cache::CoverCache;
use crate::assets::IconName;
use crate::theme::palette;

const ALBUM_COUNT_SUFFIX: &str = "albums";
const TILE_WIDTH: f32 = 160.0;
const TILE_GAP: f32 = 20.0;

pub(super) struct OpenArtist(pub(super) ArtistId);

const CARD_TEXT_GAP: f32 = 2.0;
const COVER_TEXT_GAP: f32 = 8.0;
const COVER_RADIUS: f32 = 8.0;
const PLACEHOLDER_ICON_SIZE: f32 = 32.0;
const NAME_SIZE: f32 = 14.0;
const SUBTITLE_SIZE: f32 = 13.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TileShape {
    Square,
    Round,
}

pub(super) struct Tile {
    pub(super) id: ElementId,
    pub(super) name: SharedString,
    pub(super) subtitle: SharedString,
    pub(super) cover: Option<Arc<Image>>,
    pub(super) placeholder: IconName,
    pub(super) shape: TileShape,
}

pub(super) fn render_cover(
    cover: Option<Arc<Image>>,
    placeholder: IconName,
    size: Pixels,
    shape: TileShape,
    cx: &App,
) -> gpui_kit::Div {
    let frame = div()
        .size(size)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .relative()
        .overflow_hidden()
        .bg(palette(cx).icon_surface);
    let frame = match shape {
        TileShape::Square => frame.rounded(px(COVER_RADIUS)),
        TileShape::Round => frame.rounded_full(),
    };
    frame.child(match cover {
        Some(image) => img(image)
            .size_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        None => svg()
            .path(placeholder.path())
            .size(px(PLACEHOLDER_ICON_SIZE))
            .text_color(palette(cx).muted_text)
            .into_any_element(),
    })
}

pub(super) struct TileMenu {
    pub(super) menu: Entity<ActionMenu>,
    pub(super) target: MenuTarget,
}

pub(super) fn render_tile(
    tile: Tile,
    width: Pixels,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    menu: Option<TileMenu>,
    cx: &App,
) -> AnyElement {
    div()
        .id(tile.id)
        .test_support()
        .cursor_pointer()
        .on_click(on_click)
        .when_some(menu, |tile, TileMenu { menu, target }| {
            tile.on_mouse_down(
                MouseButton::Right,
                move |event: &MouseDownEvent, window, cx| {
                    menu.update(cx, |menu, cx| {
                        menu.open(target.clone(), event.position, window, cx);
                    });
                },
            )
        })
        .w(width)
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(CARD_TEXT_GAP))
        .child(
            render_cover(tile.cover, tile.placeholder, width, tile.shape, cx)
                .mb(px(COVER_TEXT_GAP)),
        )
        .child(div().text_size(px(NAME_SIZE)).truncate().child(tile.name))
        .child(
            div()
                .text_size(px(SUBTITLE_SIZE))
                .text_color(palette(cx).muted_text)
                .truncate()
                .child(tile.subtitle),
        )
        .into_any_element()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AlbumSubtitle {
    Artist,
    Year,
}

impl AlbumSubtitle {
    fn of(self, album: &Album) -> SharedString {
        match self {
            Self::Artist => album.artist.clone().unwrap_or_default().into(),
            Self::Year => album
                .year
                .map_or_else(String::new, |year| year.to_string())
                .into(),
        }
    }
}

pub(super) fn render_album_tiles<V: EventEmitter<OpenAlbum>>(
    prefix: &'static str,
    albums: &[Album],
    subtitle: AlbumSubtitle,
    covers: &Entity<CoverCache>,
    menu: Option<&Entity<ActionMenu>>,
    cx: &mut Context<V>,
) -> AnyElement {
    let tiles = albums
        .iter()
        .enumerate()
        .map(|(position, album)| {
            let cover = album
                .cover_art
                .as_ref()
                .and_then(|id| covers.update(cx, |covers, cx| covers.cover(id, cx)));
            let id = album.id.clone();
            let view = cx.entity().downgrade();
            render_tile(
                Tile {
                    id: (prefix, position).into(),
                    name: album.name.clone().into(),
                    subtitle: subtitle.of(album),
                    cover,
                    placeholder: IconName::Album,
                    shape: TileShape::Square,
                },
                px(TILE_WIDTH),
                move |_, _, cx| {
                    if let Some(view) = view.upgrade() {
                        view.update(cx, |_, cx| cx.emit(OpenAlbum(id.clone())));
                    }
                },
                menu.map(|menu| TileMenu {
                    menu: menu.clone(),
                    target: MenuTarget::Album(album.clone()),
                }),
                cx,
            )
        })
        .collect::<Vec<_>>();
    div()
        .flex()
        .flex_wrap()
        .gap(px(TILE_GAP))
        .children(tiles)
        .into_any_element()
}

pub(super) fn render_artist_tiles<V: EventEmitter<OpenArtist>>(
    prefix: &'static str,
    artists: &[Artist],
    covers: &Entity<CoverCache>,
    cx: &mut Context<V>,
) -> AnyElement {
    let tiles = artists
        .iter()
        .enumerate()
        .map(|(position, artist)| {
            let cover = artist
                .cover_art
                .as_ref()
                .and_then(|id| covers.update(cx, |covers, cx| covers.cover(id, cx)));
            let id = artist.id.clone();
            let view = cx.entity().downgrade();
            render_tile(
                Tile {
                    id: (prefix, position).into(),
                    name: artist.name.clone().into(),
                    subtitle: artist
                        .album_count
                        .map_or_else(String::new, |count| format!("{count} {ALBUM_COUNT_SUFFIX}"))
                        .into(),
                    cover,
                    placeholder: IconName::Artist,
                    shape: TileShape::Round,
                },
                px(TILE_WIDTH),
                move |_, _, cx| {
                    if let Some(view) = view.upgrade() {
                        view.update(cx, |_, cx| cx.emit(OpenArtist(id.clone())));
                    }
                },
                None,
                cx,
            )
        })
        .collect::<Vec<_>>();
    div()
        .flex()
        .flex_wrap()
        .gap(px(TILE_GAP))
        .children(tiles)
        .into_any_element()
}
