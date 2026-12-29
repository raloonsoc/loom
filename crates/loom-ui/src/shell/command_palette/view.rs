use loom_domain::ResultKind;
use rune::{Cx, El, ScrollSpec, Spring, TextEdit, TextStyle, Transition, Tx, col, icon, row, text};

use super::actions::{self, PaletteAction};
use super::chips;
use super::entries::{Line, Section, lines};
use super::footer;
use super::rows::{self, RowPlace};
use super::{CommandPalette, Results};
use crate::keymap::{
    APP_SHELL_CONTEXT, COMMAND_PALETTE_CONTEXT, CloseCommandPalette, NextPaletteFilter,
    PaletteAddToQueue, PalettePlayNext, PaletteStartRadio, PreviousPaletteFilter, SelectNextResult,
    SelectPreviousResult,
};
use crate::shell::library::LibraryContent;
use crate::shell::screen::Screen;
use crate::shell::{Browser, Shell};
use crate::text_field::text_field_opt;
use crate::theme::gpui_text_style;
use crate::visual::{EDGE_FADE, fade_edges};
use crate::{ActiveTheme, IconName, Palette, glass_surface, menu_entrance};

pub(in crate::shell) const PALETTE_ID: &str = "command-palette";
pub(in crate::shell) const PALETTE_INPUT_ID: &str = "command-palette-input";
const RESULTS_ID: &str = "command-palette-results";
const PALETTE_BODY_ID: &str = "command-palette-body";
const STATUS_ID: &str = "palette-status";
const INPUT_ROW_ID: &str = "palette-input";
pub(super) const PALETTE_FRAME_ID: &str = "command-palette-frame";
const INPUT_LABEL: &str = "Search music";
const PLACEHOLDER: &str = "Search songs, albums, and artists";

const HINT: &str = "Find songs, albums, and artists on your server.";
const SEARCHING_LABEL: &str = "Searching…";
const FAILED_LABEL: &str = "Couldn't search the server.";
const NO_RESULTS_PREFIX: &str = "No results for";
const TOP_RESULT_HEADING: &str = "Top result";
const SONGS_HEADING: &str = "Songs";
const ALBUMS_HEADING: &str = "Albums";
const ARTISTS_HEADING: &str = "Artists";
const LYRICS_HEADING: &str = "In lyrics";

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
const REGULAR_WEIGHT: f32 = 400.0;
const INPUT_HEIGHT: f32 = 32.0;
const INPUT_PADDING_X: f32 = 10.0;
const INPUT_GAP: f32 = 6.0;
const INPUT_SIZE: f32 = 14.0;
const INPUT_LINE_HEIGHT: f32 = 20.0;

const INPUT_FONT: TextStyle = TextStyle::new(INPUT_SIZE, REGULAR_WEIGHT).lh(INPUT_LINE_HEIGHT);

const fn section_key(section: Section) -> &'static str {
    match section {
        Section::Top => "palette-heading-top",
        Section::Kind(ResultKind::Song) => "palette-heading-songs",
        Section::Kind(ResultKind::Album) => "palette-heading-albums",
        Section::Kind(ResultKind::Artist) => "palette-heading-artists",
        Section::Lyrics => "palette-heading-lyrics",
    }
}

const fn section_heading(section: Section) -> &'static str {
    match section {
        Section::Top => TOP_RESULT_HEADING,
        Section::Kind(ResultKind::Song) => SONGS_HEADING,
        Section::Kind(ResultKind::Album) => ALBUMS_HEADING,
        Section::Kind(ResultKind::Artist) => ARTISTS_HEADING,
        Section::Lyrics => LYRICS_HEADING,
    }
}

fn render_status(message: String, palette: &Palette, scale: f32) -> El {
    col().key(STATUS_ID).w_full().padding(STATUS_PADDING).child(
        text(message)
            .w_full()
            .wrap()
            .motion(Spring::NONE)
            .font(gpui_text_style(STATUS_SIZE, REGULAR_WEIGHT, scale))
            .color(palette.muted_text.into()),
    )
}

fn render_heading(section: Section, palette: &Palette, scale: f32) -> El {
    row()
        .key(section_key(section))
        .shrink_by(0.0)
        .px(HEADING_PADDING_X)
        .pt(HEADING_PADDING_TOP)
        .pb(HEADING_PADDING_BOTTOM)
        .child(
            text(section_heading(section).to_uppercase())
                .motion(Spring::NONE)
                .font(gpui_text_style(HEADING_SIZE, REGULAR_WEIGHT, scale))
                .color(palette.muted_text.into()),
        )
}

fn render_results(
    browser: &Browser,
    palette_state: &CommandPalette,
    theme: &ActiveTheme,
    scale: f32,
) -> Vec<El> {
    let palette = &theme.palette;
    let (query, found) = match &palette_state.results {
        Results::Idle => return vec![render_status(HINT.to_owned(), palette, scale)],
        Results::Searching => {
            return vec![render_status(SEARCHING_LABEL.to_owned(), palette, scale)];
        }
        Results::Failed => return vec![render_status(FAILED_LABEL.to_owned(), palette, scale)],
        Results::Ready { query, found } => (query, found),
    };
    if found.is_empty() {
        return vec![render_status(
            format!("{NO_RESULTS_PREFIX} “{query}”."),
            palette,
            scale,
        )];
    }
    lines(found, palette_state.filter)
        .into_iter()
        .filter_map(|line| match line {
            Line::Heading(section) => Some(render_heading(section, palette, scale)),
            Line::Row {
                entry,
                top,
                position,
            } => rows::row_for(found, entry, top).map(|row| {
                let place = RowPlace {
                    entry,
                    top,
                    selected: position == palette_state.selected,
                };
                rows::render(browser, row, place, theme, scale)
            }),
        })
        .collect()
}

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

fn palette_body(shell: &Shell, cx: &mut Cx<Shell>) -> El {
    let Some(browser) = shell.browser() else {
        return rune::el();
    };
    let theme = shell.theme_for(cx);
    let scale = cx.env().scale;
    cx.foreground(theme.palette.text.into());
    cx.reduced_motion(shell.reduces_motion(cx.system_reduced_motion()));
    let palette_state = &browser.palette;
    let results = fade_edges(
        &theme.palette,
        col()
            .key(RESULTS_ID)
            .w_full()
            .max_h(RESULTS_MAX_HEIGHT)
            .min_h(0.0)
            .shrink_by(1.0)
            .scroll(ScrollSpec::default())
            .no_scroll_anchor()
            .children(render_results(browser, palette_state, &theme, scale)),
    )
    .scroll_margin(EDGE_FADE);
    col()
        .w_full()
        .min_h(0.0)
        .max_h_full()
        .shrink_by(1.0)
        .child(input_row(palette_state, &theme))
        .child(chips::render(palette_state, &theme, scale))
        .child(results)
        .children(actions::render(palette_state, &theme, scale))
        .child(footer::render(palette_state, &theme, scale))
}

pub(super) fn render(shell: &Shell, theme: &ActiveTheme) -> El {
    let Some(browser) = shell.browser() else {
        return rune::el();
    };
    let palette = &theme.palette;
    let body = col()
        .key(PALETTE_BODY_ID)
        .w_full()
        .min_h(0.0)
        .max_h_full()
        .shrink_by(1.0)
        .retained(&browser.palette.region, palette_body);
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
    let panel = glass_surface(panel, PALETTE_RADIUS, palette);
    let panel = menu_entrance(super::super::shell_keys(panel));
    row()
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
        .child(panel)
}
