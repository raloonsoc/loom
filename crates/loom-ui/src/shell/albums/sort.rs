use loom_domain::AlbumSort;
use rune::{
    Align, Cursor, El, Key, KeyEvent, Mods, Side, Spring, Transition, Tx, col, icon, row, text,
};

use super::super::library::AlbumSlot;
use super::super::{LibraryView, Shell};
use crate::theme::gpui_text_style;
use crate::visual::button_press;
use crate::visual::hoverable;
use crate::{IconName, Palette, glass_surface};

const SORT_BUTTON_ID: &str = "album-sort";
const SORT_MENU_ID: &str = "album-sort-menu";
const SORT_OPTION_PREFIX: &str = "album-sort-option";
const BUTTON_HEIGHT: f32 = 32.0;
const BUTTON_PADDING_X: f32 = 10.0;
const BUTTON_GAP: f32 = 6.0;
const BUTTON_RADIUS: f32 = 8.0;
const TEXT_SIZE: f32 = 13.0;
const TEXT_WEIGHT: f32 = 400.0;
const ICON_SIZE: f32 = 14.0;
const WINDOW_MARGIN: f32 = 8.0;
const MENU_OFFSET_Y: f32 = 6.0;
const MENU_WIDTH: f32 = 200.0;
const MENU_RADIUS: f32 = 12.0;
const MENU_PADDING: f32 = 6.0;
const ROW_HEIGHT: f32 = 32.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_PADDING_X: f32 = 8.0;

impl Shell {
    pub(in crate::shell) fn close_album_sort_menu(&mut self) {
        self.album_sort_menu = None;
    }
}

pub(in crate::shell) struct SortMenu {
    anchor: Option<[f32; 4]>,
    highlighted: usize,
}

const fn label(sort: AlbumSort) -> &'static str {
    match sort {
        AlbumSort::Title => "Title",
        AlbumSort::Artist => "Artist",
        AlbumSort::RecentlyAdded => "Recently added",
        AlbumSort::MostPlayed => "Most played",
        AlbumSort::RecentlyPlayed => "Recently played",
    }
}

pub(super) fn button(sort: AlbumSort, palette: &Palette, scale: f32) -> El {
    let glyph = |name: IconName| icon(name.icon(), ICON_SIZE).color(palette.muted_text.into());
    let button = hoverable(row(), palette)
        .key(SORT_BUTTON_ID)
        .h(BUTTON_HEIGHT)
        .shrink_by(0.0)
        .items_center()
        .px(BUTTON_PADDING_X)
        .gap(BUTTON_GAP)
        .radius(BUTTON_RADIUS)
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .on_press(|shell: &mut Shell, tx: &mut Tx| {
            if shell.album_sort_menu.is_some() {
                close(shell);
                return;
            }
            shell.album_sort_menu = Some(SortMenu {
                anchor: tx
                    .press_point()
                    .map(|pos| [pos.window_x, pos.window_y, 0.0, 0.0]),
                highlighted: AlbumSort::ALL
                    .iter()
                    .position(|sort| *sort == shell.settings.album_sort)
                    .unwrap_or_default(),
            });
            tx.focus(SORT_MENU_ID, false);
        })
        .focusable(false)
        .child(glyph(IconName::Sort))
        .child(text(label(sort)).font(gpui_text_style(TEXT_SIZE, TEXT_WEIGHT, scale)))
        .child(glyph(IconName::Collapse));
    button_press(button)
}

pub(in crate::shell) fn menu(shell: &Shell, palette: &Palette, scale: f32) -> Option<El> {
    let menu = shell.album_sort_menu.as_ref()?;
    shell.shown_albums()?;
    let selected = shell.settings.album_sort;
    let options =
        AlbumSort::ALL.into_iter().enumerate().map(|(index, sort)| {
            let mut option = row()
                .key(format!("{SORT_OPTION_PREFIX}-{index}"))
                .h(ROW_HEIGHT)
                .px(ROW_PADDING_X)
                .items_center()
                .justify_between()
                .radius(ROW_RADIUS)
                .cursor(Cursor::Pointer)
                .motion(Spring::NONE)
                .on_hover(move |shell: &mut Shell| {
                    if let Some(menu) = &mut shell.album_sort_menu {
                        menu.highlighted = index;
                    }
                })
                .on_press(move |shell: &mut Shell, tx: &mut Tx| choose(shell, sort, tx))
                .focusable(false)
                .child(text(label(sort)).font(gpui_text_style(TEXT_SIZE, TEXT_WEIGHT, scale)));
            if menu.highlighted == index {
                option = option.fill(palette.hover_background.into());
            }
            option.children((selected == sort).then(|| {
                icon(IconName::Check.icon(), ICON_SIZE).color(palette.accent_text().into())
            }))
        });
    let panel = glass_surface(
        col()
            .key(SORT_MENU_ID)
            .w(MENU_WIDTH)
            .padding(MENU_PADDING)
            .role("menu")
            .focusable(true)
            .modal(true, Shell::close_album_sort_menu)
            .modal_secondary_repost(true)
            .on_key_preview(on_key)
            .children(options),
        MENU_RADIUS,
        palette,
    );
    let panel = if let Some(anchor) = menu.anchor {
        panel.anchored_rect(anchor, Side::Bottom, Align::End, MENU_OFFSET_Y)
    } else {
        panel.anchored(SORT_BUTTON_ID, Side::Bottom, Align::End, MENU_OFFSET_Y)
    };
    Some(
        panel
            .anchored_margin(WINDOW_MARGIN)
            .transition(Transition::none()),
    )
}

fn on_key(shell: &mut Shell, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.mods != Mods::default() {
        return false;
    }
    let Some(menu) = &mut shell.album_sort_menu else {
        return false;
    };
    match event.key {
        Key::Escape | Key::Left => close(shell),
        Key::Up => menu.highlighted = menu.highlighted.saturating_sub(1),
        Key::Down => menu.highlighted = (menu.highlighted + 1).min(AlbumSort::ALL.len() - 1),
        Key::Enter => {
            let sort = AlbumSort::ALL[menu.highlighted];
            choose(shell, sort, tx);
        }
        _ => return false,
    }
    true
}

fn close(shell: &mut Shell) {
    shell.close_album_sort_menu();
}

fn choose(shell: &mut Shell, sort: AlbumSort, tx: &mut Tx) {
    close(shell);
    if shell.settings.album_sort == sort {
        return;
    }
    let Some((page, scroll)) = shell
        .shown_albums()
        .map(|page| (page.id, page.scroll.clone()))
    else {
        return;
    };
    let slot = AlbumSlot::View(LibraryView::Albums);
    let Some(browser) = shell.browser_mut() else {
        return;
    };
    let owner = browser.id;
    let Some(list) = browser.album_list_mut(slot, page) else {
        return;
    };
    list.sort(sort);
    browser.sync_decades();
    scroll.reset(tx);
    shell.change_settings(|settings| settings.album_sort = sort);
    shell.start_album_load(owner, slot, page);
}
