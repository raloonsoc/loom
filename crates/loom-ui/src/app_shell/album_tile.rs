use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, Image, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, Pixels, SharedString, StatefulInteractiveElement, Styled, StyledImage,
    TestSupportExt, Window, div, img, px, svg,
};

use crate::assets::IconName;
use crate::theme::palette;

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

pub(super) fn render_tile(
    tile: Tile,
    width: Pixels,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    div()
        .id(tile.id)
        .test_support()
        .cursor_pointer()
        .on_click(on_click)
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
