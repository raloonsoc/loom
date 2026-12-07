use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, TestSupportExt, div, px,
};

use super::CommandPalette;
use super::entries::Filter;
use crate::theme::palette;

const CHIP_GAP: f32 = 6.0;
const CHIPS_PADDING_X: f32 = 6.0;
const CHIPS_PADDING_Y: f32 = 6.0;
const CHIP_HEIGHT: f32 = 24.0;
const CHIP_PADDING_X: f32 = 10.0;
const CHIP_SIZE: f32 = 12.0;

impl CommandPalette {
    pub(super) fn render_chips(&self, cx: &mut Context<Self>) -> AnyElement {
        let found = self.found();
        let offered = Filter::ALL
            .into_iter()
            .filter(|filter| filter.offered(found))
            .collect::<Vec<_>>();
        let chips = offered.into_iter().map(|filter| {
            let selected = filter == self.filter;
            div()
                .id(filter.chip_id())
                .test_support()
                .h(px(CHIP_HEIGHT))
                .px(px(CHIP_PADDING_X))
                .flex()
                .items_center()
                .rounded_full()
                .border_1()
                .text_size(px(CHIP_SIZE))
                .cursor_pointer()
                .when_else(
                    selected,
                    |chip| {
                        chip.bg(palette(cx).accent)
                            .border_color(palette(cx).accent)
                            .text_color(palette(cx).on_accent)
                    },
                    |chip| {
                        chip.border_color(palette(cx).border)
                            .text_color(palette(cx).muted_text)
                            .hover(|chip| chip.bg(palette(cx).hover_background))
                    },
                )
                .on_click(cx.listener(move |palette, _, _, cx| palette.set_filter(filter, cx)))
                .child(filter.label())
        });
        div()
            .flex()
            .gap(px(CHIP_GAP))
            .px(px(CHIPS_PADDING_X))
            .py(px(CHIPS_PADDING_Y))
            .children(chips)
            .into_any_element()
    }
}
