use rune::{Cursor, El, Icon, Spring, TextEdit, TextStyle, Tx, icon, row};

use super::super::Shell;
use super::super::album_page::{FILTER_ID, FILTER_PLACEHOLDER};
use super::super::library::LibraryContent;
use super::super::screen::{Page, Screen};
use crate::Palette;
use crate::text_field::text_field_opt;
use crate::theme::FOCUS_RING_WIDTH;
use crate::visual::button_press;
use crate::{ActiveTheme, IconName, Rgba};

pub(in crate::shell) const FILTER_CLEAR_ID: &str = "album-filter-clear";
const FILTER_LABEL: &str = "Filter songs";
const CLEAR_LABEL: &str = "Clear filter";
const FILTER_WIDTH: f32 = 220.0;
const FILTER_HEIGHT: f32 = 32.0;
const FILTER_MARGIN_RIGHT: f32 = 16.0;
const FILTER_PADDING_X: f32 = 10.0;
const FILTER_GAP: f32 = 6.0;
const FILTER_RADIUS: f32 = 6.0;
const FILTER_BORDER: f32 = 1.0;
const FILTER_ICON_SIZE: f32 = 14.0;
const FILTER_TEXT_SIZE: f32 = 14.0;
const FILTER_TEXT_WEIGHT: f32 = 400.0;
const FILTER_LINE_HEIGHT: f32 = 20.0;
const CLEAR_ICON_SIZE: f32 = 12.0;
const CLEAR_OPACITY: f32 = 0.9;

const INPUT_FONT: TextStyle =
    TextStyle::new(FILTER_TEXT_SIZE, FILTER_TEXT_WEIGHT).lh(FILTER_LINE_HEIGHT);

static CLEAR_ICON: Icon = Icon::svg(
    "clear.svg",
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>"#,
);

pub(super) fn render(shell: &Shell, theme: &ActiveTheme) -> Option<El> {
    let edit = album_filter(shell)?;
    let colors = theme.input_colors();
    let empty = edit.text.is_empty();
    let field = text_field_opt(edit, INPUT_FONT, FILTER_LABEL, album_filter_mut)
        .key(FILTER_ID)
        .grow(1.0)
        .min_w(0.0)
        .placeholder(FILTER_PLACEHOLDER, colors.placeholder.into())
        .color(colors.foreground.into());
    Some(
        row()
            .w(FILTER_WIDTH)
            .h(FILTER_HEIGHT)
            .mr(FILTER_MARGIN_RIGHT)
            .shrink_by(0.0)
            .px(FILTER_PADDING_X)
            .gap(FILTER_GAP)
            .items_center()
            .radius(FILTER_RADIUS)
            .border_layout()
            .border(FILTER_BORDER, colors.border.into())
            .fill(colors.background.into())
            .color(colors.foreground.into())
            .motion(Spring::NONE)
            .focus_within_ring(FOCUS_RING_WIDTH, 0.0, theme.focus_ring().into())
            .child(
                icon(IconName::Search.icon(), FILTER_ICON_SIZE)
                    .color(theme.palette.muted_text.into()),
            )
            .child(field)
            .children((!empty).then(|| clear_button(&theme.palette, colors.foreground))),
    )
}

fn album_filter(shell: &Shell) -> Option<&TextEdit> {
    let Screen::Library {
        page: Page::Library(_),
        content: LibraryContent::Ready(browser),
        ..
    } = &shell.screen
    else {
        return None;
    };
    browser.album.as_ref()?.ready_filter()
}

fn album_filter_mut(shell: &mut Shell) -> Option<&mut TextEdit> {
    let Screen::Library {
        page: Page::Library(_),
        content: LibraryContent::Ready(browser),
        ..
    } = &mut shell.screen
    else {
        return None;
    };
    browser.album.as_mut()?.ready_filter_mut()
}

fn clear_button(palette: &Palette, foreground: Rgba) -> El {
    let ink = match palette.contrast.theme() {
        Some(theme) => theme.text,
        None => Rgba {
            a: foreground.a * CLEAR_OPACITY,
            ..foreground
        },
    };
    let button = row()
        .key(FILTER_CLEAR_ID)
        .cursor(Cursor::Default)
        .motion(Spring::NONE)
        .on_press(|shell: &mut Shell, tx: &mut Tx| {
            if let Some(edit) = album_filter_mut(shell) {
                edit.replace_text(String::new());
            }
            tx.focus(FILTER_ID, false);
        })
        .focusable(false)
        .role("button")
        .label(CLEAR_LABEL)
        .help(CLEAR_LABEL)
        .child(icon(&CLEAR_ICON, CLEAR_ICON_SIZE).color(ink.into()));
    button_press(button)
}
