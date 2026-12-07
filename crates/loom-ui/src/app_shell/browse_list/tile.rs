use gpui_kit::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Pixels, Rgba, SharedString, StatefulInteractiveElement, Styled, TestSupportExt, div,
    linear_color_stop, linear_gradient, px, rgb, rgba,
};

use super::{BrowseList, BrowseRow};
use crate::app_shell::album_filter::OpenAlbumFilter;

const TILE_ASPECT: f32 = 0.56;
const TILE_RADIUS: f32 = 10.0;
const TILE_PADDING: f32 = 16.0;
const TITLE_SIZE: f32 = 20.0;
const DETAIL_SIZE: f32 = 13.0;
const GRADIENT_ANGLE: f32 = 135.0;
const GRADIENT_START: f32 = 0.0;
const GRADIENT_END: f32 = 1.0;
const HOVER_OPACITY: f32 = 0.88;
const HASH_MULTIPLIER: usize = 31;
const TILE_TEXT: u32 = 0x00ff_ffff;
const TILE_DETAIL_TEXT: u32 = 0xffff_ffcc;

const TILE_COLORS: [(u32, u32); 12] = [
    (0x007b_8cff, 0x004b_4fd8),
    (0x002f_6f86, 0x0016_3847),
    (0x00f2_895c, 0x00c2_452f),
    (0x005f_6b7a, 0x002b_323d),
    (0x00b0_7ad8, 0x006a_45b8),
    (0x003a_a0e0, 0x001f_63b8),
    (0x002f_b381, 0x0013_775a),
    (0x008f_3ff0, 0x004a_14b0),
    (0x00f0_567a, 0x00b0_244f),
    (0x00e8_a020, 0x00b8_6a10),
    (0x0045_454c, 0x0020_2024),
    (0x005a_9e1a, 0x002f_6610),
];

pub(super) fn tile_colors(title: &str) -> (Rgba, Rgba) {
    let hash = title.bytes().fold(0_usize, |hash, byte| {
        hash.wrapping_mul(HASH_MULTIPLIER)
            .wrapping_add(usize::from(byte))
    });
    let (start, end) = TILE_COLORS[hash % TILE_COLORS.len()];
    (rgb(start), rgb(end))
}

pub(super) fn tile_height(width: Pixels) -> Pixels {
    width * TILE_ASPECT
}

impl BrowseList {
    pub(super) fn render_tile(
        id: ElementId,
        row: &BrowseRow,
        width: Pixels,
        cx: &Context<Self>,
    ) -> AnyElement {
        let filter = row.filter.clone();
        let (start, end) = tile_colors(&row.title);
        div()
            .id(id)
            .test_support()
            .w(width)
            .h(tile_height(width))
            .flex_none()
            .p(px(TILE_PADDING))
            .flex()
            .flex_col()
            .justify_between()
            .rounded(px(TILE_RADIUS))
            .bg(linear_gradient(
                GRADIENT_ANGLE,
                linear_color_stop(start, GRADIENT_START),
                linear_color_stop(end, GRADIENT_END),
            ))
            .cursor_pointer()
            .hover(|tile| tile.opacity(HOVER_OPACITY))
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenAlbumFilter(filter.clone()))))
            .child(
                div()
                    .text_size(px(TITLE_SIZE))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(TILE_TEXT))
                    .line_clamp(2)
                    .child(row.title.clone()),
            )
            .child(
                div()
                    .text_size(px(DETAIL_SIZE))
                    .text_color(rgba(TILE_DETAIL_TEXT))
                    .child(SharedString::clone(&row.detail)),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::tile_colors;

    #[test]
    fn a_title_always_gets_the_same_colors() {
        assert_eq!(tile_colors("Rock"), tile_colors("Rock"));
    }

    #[test]
    fn different_titles_spread_across_several_colors() {
        let titles = [
            "Ballad",
            "Dance",
            "Electronic",
            "Folk",
            "Pop",
            "R&B",
            "Rap",
            "Rock",
            "Soul",
        ];

        let colors = titles
            .iter()
            .map(|title| format!("{:?}", tile_colors(title)))
            .collect::<HashSet<_>>();

        assert!(colors.len() > titles.len() / 2, "{colors:?}");
    }
}
