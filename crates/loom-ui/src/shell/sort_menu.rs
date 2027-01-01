use loom_domain::{AlbumSort, PlaylistSort};
use rune::{
    Align, Cursor, El, Key, KeyEvent, Mods, Side, Spring, Transition, Tx, col, icon, row, text,
};

use super::{Shell, albums, playlist_page};
use crate::theme::gpui_text_style;
use crate::{ActiveTheme, IconName, glass_surface};

const TEXT_SIZE: f32 = 13.0;
const TEXT_WEIGHT: f32 = 400.0;
const ICON_SIZE: f32 = 14.0;
const WINDOW_MARGIN: f32 = 8.0;
const MENU_OFFSET_Y: f32 = 6.0;
const MENU_WIDTH: f32 = 200.0;
const MENU_RADIUS: f32 = 18.0;
const MENU_PADDING: f32 = 6.0;
const ROW_HEIGHT: f32 = 32.0;
const ROW_RADIUS: f32 = 12.0;
const ROW_PADDING_X: f32 = 8.0;

impl Shell {
    pub(super) fn close_sort_menu(&mut self) {
        self.sort_menu = None;
    }
}

pub(super) struct SortMenu {
    kind: SortKind,
    anchor: Option<[f32; 4]>,
    highlighted: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SortKind {
    Albums,
    Playlist,
}

impl SortKind {
    pub(super) const fn button_id(self) -> &'static str {
        match self {
            Self::Albums => "album-sort",
            Self::Playlist => "playlist-sort",
        }
    }

    pub(super) const fn menu_id(self) -> &'static str {
        match self {
            Self::Albums => "album-sort-menu",
            Self::Playlist => "playlist-sort-menu",
        }
    }

    pub(super) fn option_id(self, index: usize) -> String {
        match self {
            Self::Albums => format!("album-sort-option-{index}"),
            Self::Playlist => format!("playlist-sort-option-{index}"),
        }
    }

    fn labels(self) -> Vec<&'static str> {
        match self {
            Self::Albums => AlbumSort::ALL.map(albums::sort::label).to_vec(),
            Self::Playlist => PlaylistSort::ALL.map(playlist_page::sort::label).to_vec(),
        }
    }

    fn chosen(self, shell: &Shell) -> Option<usize> {
        match self {
            Self::Albums => {
                shell.shown_albums()?;
                AlbumSort::ALL
                    .iter()
                    .position(|sort| *sort == shell.settings.album_sort)
            }
            Self::Playlist => {
                let page = shell.browser()?.playlist.as_ref()?;
                PlaylistSort::ALL
                    .iter()
                    .position(|sort| *sort == page.tracks.order())
            }
        }
    }

    fn choose(self, shell: &mut Shell, index: usize, tx: &mut Tx) {
        close(shell);
        match self {
            Self::Albums => {
                if let Some(&sort) = AlbumSort::ALL.get(index) {
                    albums::sort::choose(shell, sort, tx);
                }
            }
            Self::Playlist => {
                if let Some(&sort) = PlaylistSort::ALL.get(index) {
                    shell.sort_open_playlist(sort);
                }
            }
        }
    }
}

pub(super) fn opened_by(button: El, kind: SortKind) -> El {
    button.on_press(move |shell: &mut Shell, tx: &mut Tx| {
        if shell.sort_menu.is_some() {
            close(shell);
            return;
        }
        shell.sort_menu = Some(SortMenu {
            kind,
            anchor: tx
                .press_point()
                .map(|pos| [pos.window_x, pos.window_y, 0.0, 0.0]),
            highlighted: kind.chosen(shell).unwrap_or_default(),
        });
        tx.focus(kind.menu_id(), false);
    })
}

pub(super) fn menu(shell: &Shell, theme: &ActiveTheme, scale: f32) -> Option<El> {
    let palette = &theme.on_glass().palette;
    let menu = shell.sort_menu.as_ref()?;
    let kind = menu.kind;
    let chosen = kind.chosen(shell)?;
    let options =
        kind.labels().into_iter().enumerate().map(|(index, label)| {
            let mut option = row()
                .key(kind.option_id(index))
                .h(ROW_HEIGHT)
                .px(ROW_PADDING_X)
                .items_center()
                .justify_between()
                .radius(ROW_RADIUS)
                .cursor(Cursor::Pointer)
                .motion(Spring::NONE)
                .on_hover(move |shell: &mut Shell| {
                    if let Some(menu) = &mut shell.sort_menu {
                        menu.highlighted = index;
                    }
                })
                .on_press(move |shell: &mut Shell, tx: &mut Tx| kind.choose(shell, index, tx))
                .focusable(false)
                .child(text(label).font(gpui_text_style(TEXT_SIZE, TEXT_WEIGHT, scale)));
            if menu.highlighted == index {
                option = option.fill(palette.hover_background.into());
            }
            option.children((chosen == index).then(|| {
                icon(IconName::Check.icon(), ICON_SIZE).color(palette.accent_text().into())
            }))
        });
    let panel = glass_surface(
        col()
            .key(kind.menu_id())
            .w(MENU_WIDTH)
            .padding(MENU_PADDING)
            .role("menu")
            .focusable(true)
            .modal(true, Shell::close_sort_menu)
            .modal_secondary_repost(true)
            .on_key_preview(on_key)
            .children(options),
        MENU_RADIUS,
        theme,
    );
    let panel = if let Some(anchor) = menu.anchor {
        panel.anchored_rect(anchor, Side::Bottom, Align::End, MENU_OFFSET_Y)
    } else {
        panel.anchored(kind.button_id(), Side::Bottom, Align::End, MENU_OFFSET_Y)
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
    let Some(menu) = &mut shell.sort_menu else {
        return false;
    };
    match event.key {
        Key::Escape | Key::Left => close(shell),
        Key::Up => menu.highlighted = menu.highlighted.saturating_sub(1),
        Key::Down => menu.highlighted = (menu.highlighted + 1).min(menu.kind.labels().len() - 1),
        Key::Enter => {
            let (kind, index) = (menu.kind, menu.highlighted);
            kind.choose(shell, index, tx);
        }
        _ => return false,
    }
    true
}

fn close(shell: &mut Shell) {
    shell.close_sort_menu();
}
