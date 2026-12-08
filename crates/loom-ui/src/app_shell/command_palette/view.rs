use gpui_kit::component::input::Input;
use gpui_kit::{
    AnyElement, App, Context, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, deferred, div, px, svg,
};
use loom_domain::ResultKind;

use super::actions::PaletteAction;
use super::entries::{Line, Section, lines};
use super::rows::{RowPlace, row};
use super::{CommandPalette, Results};
use crate::app_shell::entrance::{MENU_RISE, entrance};
use crate::app_shell::glass::glass_surface;
use crate::assets::IconName;
use crate::keymap::{
    COMMAND_PALETTE_CONTEXT, CloseCommandPalette, NextPaletteFilter, PaletteAddToQueue,
    PalettePlayNext, PaletteStartRadio, PreviousPaletteFilter, SelectNextResult,
    SelectPreviousResult,
};
use crate::theme::palette;

pub(in crate::app_shell) const PALETTE_ID: &str = "command-palette";
pub(in crate::app_shell) const INPUT_ID: &str = "command-palette-input";
const RESULTS_ID: &str = "command-palette-results";
const PALETTE_ENTRANCE_ID: &str = "command-palette-entrance";
const INPUT_LABEL: &str = "Search music";

const HINT: &str = "Find songs, albums, and artists on your server.";
const SEARCHING_LABEL: &str = "Searching…";
const FAILED_LABEL: &str = "Couldn't search the server.";
const NO_RESULTS_PREFIX: &str = "No results for";
const TOP_RESULT_HEADING: &str = "Top result";
const SONGS_HEADING: &str = "Songs";
const ALBUMS_HEADING: &str = "Albums";
const ARTISTS_HEADING: &str = "Artists";
const LYRICS_HEADING: &str = "In lyrics";

const PALETTE_PRIORITY: usize = 2;
const PALETTE_WIDTH: f32 = 640.0;
const PALETTE_TOP: f32 = 96.0;
const PALETTE_MARGIN: f32 = 16.0;
const PALETTE_RADIUS: f32 = 16.0;
const PALETTE_PADDING: f32 = 8.0;
const RESULTS_MAX_HEIGHT: f32 = 440.0;
const SEARCH_ICON_SIZE: f32 = 16.0;
const STATUS_PADDING: f32 = 16.0;
const STATUS_SIZE: f32 = 13.0;
const HEADING_SIZE: f32 = 11.0;
const HEADING_PADDING_X: f32 = 10.0;
const HEADING_PADDING_TOP: f32 = 10.0;
const HEADING_PADDING_BOTTOM: f32 = 4.0;

const fn section_heading(section: Section) -> &'static str {
    match section {
        Section::Top => TOP_RESULT_HEADING,
        Section::Kind(ResultKind::Song) => SONGS_HEADING,
        Section::Kind(ResultKind::Album) => ALBUMS_HEADING,
        Section::Kind(ResultKind::Artist) => ARTISTS_HEADING,
        Section::Lyrics => LYRICS_HEADING,
    }
}

fn render_status(message: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .p(px(STATUS_PADDING))
        .text_size(px(STATUS_SIZE))
        .text_color(palette(cx).muted_text)
        .child(message.into())
        .into_any_element()
}

fn render_heading(heading: &'static str, cx: &App) -> AnyElement {
    div()
        .flex_none()
        .px(px(HEADING_PADDING_X))
        .pt(px(HEADING_PADDING_TOP))
        .pb(px(HEADING_PADDING_BOTTOM))
        .text_size(px(HEADING_SIZE))
        .text_color(palette(cx).muted_text)
        .child(heading.to_uppercase())
        .into_any_element()
}

impl CommandPalette {
    fn render_results(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (query, found) = match &self.results {
            Results::Idle => return vec![render_status(HINT, cx)],
            Results::Searching => return vec![render_status(SEARCHING_LABEL, cx)],
            Results::Failed => return vec![render_status(FAILED_LABEL, cx)],
            Results::Ready { query, found } => (query, found),
        };
        if found.is_empty() {
            return vec![render_status(format!("{NO_RESULTS_PREFIX} “{query}”."), cx)];
        }
        lines(found, self.filter)
            .into_iter()
            .filter_map(|line| match line {
                Line::Heading(section) => Some(render_heading(section_heading(section), cx)),
                Line::Row {
                    entry,
                    top,
                    position,
                } => row(found, entry, top).map(|row| {
                    let place = RowPlace {
                        entry,
                        top,
                        selected: position == self.selected,
                    };
                    self.render_row(row, place, cx)
                }),
            })
            .collect()
    }
}

impl Render for CommandPalette {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        let panel = glass_surface(
            div()
                .id(PALETTE_ID)
                .test_support()
                .key_context(COMMAND_PALETTE_CONTEXT)
                .occlude()
                .w_full()
                .max_w(px(PALETTE_WIDTH))
                .max_h_full()
                .p(px(PALETTE_PADDING))
                .flex()
                .flex_col()
                .text_color(palette(cx).text)
                .on_mouse_down_out(cx.listener(|palette, _, window, cx| palette.close(window, cx)))
                .on_action(cx.listener(|palette, _: &CloseCommandPalette, window, cx| {
                    palette.close(window, cx);
                }))
                .on_action(cx.listener(|palette, _: &NextPaletteFilter, _, cx| {
                    palette.set_filter(palette.filter.next(palette.found()), cx);
                }))
                .on_action(cx.listener(|palette, _: &PreviousPaletteFilter, _, cx| {
                    palette.set_filter(palette.filter.previous(palette.found()), cx);
                }))
                .on_action(cx.listener(|palette, _: &SelectNextResult, _, cx| {
                    palette.move_selection(1, cx);
                }))
                .on_action(cx.listener(|palette, _: &SelectPreviousResult, _, cx| {
                    palette.move_selection(-1, cx);
                }))
                .on_action(cx.listener(|palette, _: &PaletteStartRadio, window, cx| {
                    palette.run_action(PaletteAction::StartRadio, window, cx);
                }))
                .on_action(cx.listener(|palette, _: &PalettePlayNext, window, cx| {
                    palette.run_action(PaletteAction::PlayNext, window, cx);
                }))
                .on_action(cx.listener(|palette, _: &PaletteAddToQueue, window, cx| {
                    palette.run_action(PaletteAction::AddToQueue, window, cx);
                })),
            PALETTE_RADIUS,
            cx,
        )
        .child(
            Input::new(&self.input)
                .id(INPUT_ID)
                .aria_label(INPUT_LABEL)
                .appearance(false)
                .prefix(
                    svg()
                        .path(IconName::Search.path())
                        .size(px(SEARCH_ICON_SIZE))
                        .text_color(palette(cx).muted_text),
                ),
        )
        .child(self.render_chips(cx))
        .child(
            div()
                .id(RESULTS_ID)
                .max_h(px(RESULTS_MAX_HEIGHT))
                .min_h(px(0.0))
                .flex_shrink_1()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .flex()
                .flex_col()
                .children(self.render_results(cx)),
        )
        .children(self.render_actions(cx))
        .child(self.render_footer(cx));
        let frame = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(PALETTE_TOP))
            .px(px(PALETTE_MARGIN))
            .pb(px(PALETTE_MARGIN))
            .child(panel);
        deferred(entrance(
            PALETTE_ENTRANCE_ID,
            frame,
            MENU_RISE,
            Styled::top,
            cx,
        ))
        .with_priority(PALETTE_PRIORITY)
        .into_any_element()
    }
}
