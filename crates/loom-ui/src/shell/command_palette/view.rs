use rune::{Cx, El, ScrollSpec, Spring, TextEdit, TextStyle, Transition, Tx, col, el, icon, row};

use super::CommandPalette;
use super::actions::{self, PaletteAction};
use super::chips;
use super::footer;
use super::results;
use crate::keymap::{
    APP_SHELL_CONTEXT, COMMAND_PALETTE_CONTEXT, CloseCommandPalette, NextPaletteFilter,
    PaletteAddToQueue, PalettePlayNext, PaletteStartRadio, PreviousPaletteFilter, SelectNextResult,
    SelectPreviousResult,
};
use crate::shell::Shell;
use crate::shell::library::LibraryContent;
use crate::shell::screen::Screen;
use crate::text_field::text_field_opt;
use crate::theme::PanelOver;
use crate::visual::{EDGE_FADE, fade_edges, glass_panel, scrim};
use crate::{ActiveTheme, IconName, menu_entrance};

pub(in crate::shell) const PALETTE_ID: &str = "command-palette";
pub(in crate::shell) const PALETTE_INPUT_ID: &str = "command-palette-input";
const RESULTS_ID: &str = "command-palette-results";
const PALETTE_BODY_ID: &str = "command-palette-body";
const INPUT_ROW_ID: &str = "palette-input";
pub(super) const SCRIM_ID: &str = "command-palette-scrim";
pub(super) const PALETTE_FRAME_ID: &str = "command-palette-frame";
const INPUT_LABEL: &str = "Search music";
const PLACEHOLDER: &str = "Search songs, albums, and artists";

const PALETTE_WIDTH: f32 = 680.0;
const PALETTE_TOP: f32 = 76.0;
const PALETTE_MARGIN: f32 = 24.0;
const PALETTE_RADIUS: f32 = 28.0;
const PALETTE_PADDING: f32 = 10.0;
const RESULTS_MAX_HEIGHT: f32 = 480.0;
const SEARCH_ICON_SIZE: f32 = 20.0;
const INPUT_HEIGHT: f32 = 48.0;
const INPUT_PADDING_X: f32 = 12.0;
const INPUT_GAP: f32 = 12.0;
const INPUT_SIZE: f32 = 20.0;
const INPUT_WEIGHT: f32 = 500.0;
const INPUT_LINE_HEIGHT: f32 = 28.0;

const INPUT_FONT: TextStyle = TextStyle::new(INPUT_SIZE, INPUT_WEIGHT).lh(INPUT_LINE_HEIGHT);

fn palette_input_mut(shell: &mut Shell) -> Option<&mut TextEdit> {
    let Screen::Library {
        content: LibraryContent::Ready(browser),
        ..
    } = &mut shell.screen
    else {
        return None;
    };
    Some(&mut browser.palette.input)
}

fn input_row(palette_state: &CommandPalette, theme: &ActiveTheme) -> El {
    let palette = &theme.palette;
    let colors = theme.input_colors();
    let field = text_field_opt(
        &palette_state.input,
        INPUT_FONT,
        INPUT_LABEL,
        palette_input_mut,
    )
    .key(PALETTE_INPUT_ID)
    .grow(1.0)
    .min_w(0.0)
    .autofocus()
    .no_focus_ring()
    .placeholder(PLACEHOLDER, colors.placeholder.into())
    .color(colors.foreground.into())
    .motion(Spring::NONE)
    .on_input_change(|shell: &mut Shell, tx: &mut Tx| {
        if shell.schedule_palette_search()
            && let Some(browser) = shell.browser()
        {
            tx.retained_only(browser.palette.region.token());
        }
    })
    .on_submit(|shell: &mut Shell, _| shell.activate_palette_selected());
    row()
        .key(INPUT_ROW_ID)
        .w_full()
        .shrink_by(0.0)
        .h(INPUT_HEIGHT)
        .px(INPUT_PADDING_X)
        .items_center()
        .gap(INPUT_GAP)
        .child(icon(IconName::Search.icon(), SEARCH_ICON_SIZE).color(palette.muted_text.into()))
        .child(field)
}

fn close_action_handler(shell: &mut Shell, _: &mut Tx) -> bool {
    shell.close_command_palette();
    true
}

fn next_filter_handler(shell: &mut Shell, tx: &mut Tx) -> bool {
    shell.step_palette_filter(true, tx);
    true
}

fn previous_filter_handler(shell: &mut Shell, tx: &mut Tx) -> bool {
    shell.step_palette_filter(false, tx);
    true
}

fn next_result_handler(shell: &mut Shell, tx: &mut Tx) -> bool {
    shell.move_palette_selection(1, tx);
    true
}

fn previous_result_handler(shell: &mut Shell, tx: &mut Tx) -> bool {
    shell.move_palette_selection(-1, tx);
    true
}

fn start_radio_handler(shell: &mut Shell, _: &mut Tx) -> bool {
    shell.run_palette_action(PaletteAction::StartRadio);
    true
}

fn play_next_handler(shell: &mut Shell, _: &mut Tx) -> bool {
    shell.run_palette_action(PaletteAction::PlayNext);
    true
}

fn add_to_queue_handler(shell: &mut Shell, _: &mut Tx) -> bool {
    shell.run_palette_action(PaletteAction::AddToQueue);
    true
}

fn palette_body(shell: &Shell, theme: &ActiveTheme, cx: &mut Cx<Shell>) -> El {
    let Some(browser) = shell.browser() else {
        return rune::el();
    };
    let scale = cx.env().scale;
    cx.foreground(theme.palette.text.into());
    cx.reduced_motion(shell.reduces_motion(cx.system_reduced_motion()));
    let palette_state = &browser.palette;
    let list = fade_edges(
        &theme.palette,
        col()
            .key(RESULTS_ID)
            .w_full()
            .max_h(RESULTS_MAX_HEIGHT)
            .min_h(0.0)
            .shrink_by(1.0)
            .scroll(ScrollSpec::default())
            .no_scroll_anchor()
            .children(results::render(browser, palette_state, theme, scale)),
    )
    .scroll_margin(EDGE_FADE);
    col()
        .w_full()
        .min_h(0.0)
        .max_h_full()
        .shrink_by(1.0)
        .child(input_row(palette_state, theme))
        .child(chips::render(palette_state, theme, scale))
        .child(list)
        .children(actions::render(palette_state, theme, scale))
        .child(footer::render(palette_state, theme, scale))
}

pub(super) fn render(shell: &Shell, theme: &ActiveTheme) -> El {
    let Some(browser) = shell.browser() else {
        return rune::el();
    };
    let inside = theme.on_glass();
    let body = col()
        .key(PALETTE_BODY_ID)
        .w_full()
        .min_h(0.0)
        .max_h_full()
        .shrink_by(1.0)
        .retained(&browser.palette.region, move |shell: &Shell, cx| {
            palette_body(shell, &inside, cx)
        });
    let panel = col()
        .key(PALETTE_ID)
        .key_context(COMMAND_PALETTE_CONTEXT)
        .key_context(APP_SHELL_CONTEXT)
        .w_full()
        .max_w(PALETTE_WIDTH)
        .max_h_full()
        .padding(PALETTE_PADDING)
        .motion(Spring::NONE)
        .modal(true, Shell::close_command_palette)
        .on_action::<Shell, CloseCommandPalette>(close_action_handler)
        .on_action::<Shell, NextPaletteFilter>(next_filter_handler)
        .on_action::<Shell, PreviousPaletteFilter>(previous_filter_handler)
        .on_action::<Shell, SelectNextResult>(next_result_handler)
        .on_action::<Shell, SelectPreviousResult>(previous_result_handler)
        .on_action::<Shell, PaletteStartRadio>(start_radio_handler)
        .on_action::<Shell, PalettePlayNext>(play_next_handler)
        .on_action::<Shell, PaletteAddToQueue>(add_to_queue_handler)
        .child(body);
    let panel = glass_panel(panel, PALETTE_RADIUS, theme, PanelOver::Scrim);
    let panel = menu_entrance(super::super::shell_keys(panel));
    let frame = row()
        .key(PALETTE_FRAME_ID)
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .justify_center()
        .items_start()
        .pt(PALETTE_TOP)
        .px(PALETTE_MARGIN)
        .pb(PALETTE_MARGIN)
        .motion(Spring::NONE)
        .transition(Transition::none())
        .child(panel);
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .motion(Spring::NONE)
        .transition(Transition::none())
        .child(scrim(SCRIM_ID, theme))
        .child(frame)
}
