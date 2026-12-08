use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    StatefulInteractiveElement, Styled, TestSupportExt, div, px,
};

use super::PlayerBar;
use crate::theme::{Veil, palette, veil};

pub(in crate::app_shell) const UP_NEXT_TAB_ID: &str = "sheet-tab-up-next";
pub(in crate::app_shell) const LYRICS_TAB_ID: &str = "sheet-tab-lyrics";
const UP_NEXT_LABEL: &str = "Up next";
const LYRICS_LABEL: &str = "Lyrics";

const PANEL_WIDTH: f32 = 460.0;
const PANEL_PADDING: f32 = 20.0;
const TAB_PADDING_X: f32 = 12.0;
const TAB_PADDING_Y: f32 = 6.0;
const TAB_STRIP_PADDING: f32 = 3.0;
const TAB_RADIUS: f32 = 8.0;
const TAB_TEXT_SIZE: f32 = 14.0;
const PANEL_OVER_BACKDROP: f32 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum PanelTab {
    #[default]
    UpNext,
    Lyrics,
}

impl PanelTab {
    const ALL: [Self; 2] = [Self::UpNext, Self::Lyrics];

    const fn id(self) -> &'static str {
        match self {
            Self::UpNext => UP_NEXT_TAB_ID,
            Self::Lyrics => LYRICS_TAB_ID,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::UpNext => UP_NEXT_LABEL,
            Self::Lyrics => LYRICS_LABEL,
        }
    }
}

impl PlayerBar {
    pub(super) fn render_side_panel(
        &self,
        over_backdrop: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut background = palette(cx).sheet_panel;
        if over_backdrop {
            background.a = PANEL_OVER_BACKDROP;
        }
        let panel = div()
            .w(px(PANEL_WIDTH))
            .flex_none()
            .h_full()
            .p(px(PANEL_PADDING))
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(palette(cx).border)
            .bg(background)
            .child(self.render_tabs(over_backdrop, cx));
        match self.panel {
            PanelTab::UpNext => self.render_up_next(panel, cx),
            PanelTab::Lyrics => self.render_lyrics(panel, cx),
        }
    }

    fn show_panel(&mut self, tab: PanelTab, cx: &mut Context<Self>) {
        self.panel = tab;
        self.load_lyrics(cx);
        cx.notify();
    }

    fn render_tabs(&self, over_backdrop: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let (strip, selected) = if over_backdrop {
            (
                veil(palette(cx), Veil::Faint),
                veil(palette(cx), Veil::Strong),
            )
        } else {
            (palette(cx).selected_background, palette(cx).raised_surface)
        };
        let tabs = PanelTab::ALL.map(|tab| self.render_tab(tab, selected, cx));
        div().flex().child(
            div()
                .p(px(TAB_STRIP_PADDING))
                .rounded(px(TAB_RADIUS))
                .flex()
                .bg(strip)
                .children(tabs),
        )
    }

    fn render_tab(
        &self,
        tab: PanelTab,
        selected_surface: Rgba,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = self.panel == tab;
        div()
            .id(tab.id())
            .test_support()
            .px(px(TAB_PADDING_X))
            .py(px(TAB_PADDING_Y))
            .rounded(px(TAB_RADIUS))
            .text_size(px(TAB_TEXT_SIZE))
            .font_weight(FontWeight::MEDIUM)
            .map(|label| {
                if selected {
                    label.bg(selected_surface)
                } else {
                    label
                        .cursor_pointer()
                        .text_color(palette(cx).muted_text)
                        .on_click(cx.listener(move |bar, _, _, cx| bar.show_panel(tab, cx)))
                }
            })
            .child(tab.label())
            .into_any_element()
    }
}
