use std::collections::HashSet;

use loom_domain::{CoverArtId, Playlist, PlaylistId};
use rune::{
    Align, Cursor, El, Key, KeyEvent, Mods, Spring, TextEdit, TextStyle, Tx, col, el, icon, row,
    text,
};

use super::Shell;
use super::album_tile::THUMB_RADIUS;
use super::cover_thumb::{cover_image, cover_key};
use super::immersive::Immersion;
use super::playlist_mosaic;
use super::sidebar::rail;
use crate::text_field::text_field_opt;
use crate::theme::{FOCUS_RING_WIDTH, Rgba, gpui_text_style, mix};
use crate::visual::outline_selected;
use crate::visual::truncated_text;
use crate::visual::{button_press, hoverable};
use crate::{ActiveTheme, CoverArea, IconName};

const SECTION_LABEL: &str = "Playlists";
const ENTRY_ID_PREFIX: &str = "sidebar-playlist";
const COVER_ID_PREFIX: &str = "sidebar-playlist-cover";
const SHELF_COVERS_KEY: &str = "sidebar-playlist-covers";
pub(super) const COVER_AREA: &str = "sidebar-playlist";
pub(super) const NEW_PLAYLIST_ID: &str = "sidebar-new-playlist";
const NEW_PLAYLIST_LABEL: &str = "New playlist";
pub(super) const NEW_PLAYLIST_NAME_ID: &str = "sidebar-new-playlist-name";
const NEW_PLAYLIST_PLACEHOLDER: &str = "Playlist name";
const SONG_SINGULAR: &str = "song";
const SONG_PLURAL: &str = "songs";

const ENTRY_GAP: f32 = 2.0;
const ENTRY_PADDING_X: f32 = 8.0;
const ENTRY_PADDING_Y: f32 = 4.0;
const ENTRY_RADIUS: f32 = 12.0;
const THUMB_SIZE: f32 = 32.0;
const THUMB_GAP: f32 = 10.0;
const NEW_PLAYLIST_SIZE: f32 = 20.0;
const NEW_PLAYLIST_RADIUS: f32 = 10.0;
const NEW_PLAYLIST_ICON: f32 = 12.0;
const DIVIDER_HEIGHT: f32 = 1.0;
const NAME_SIZE: f32 = 14.0;
const COUNT_SIZE: f32 = 12.0;
const SECTION_LABEL_SIZE: f32 = 12.0;
const SECTION_LABEL_GAP: f32 = 6.0;

const INPUT_HEIGHT: f32 = 32.0;
const INPUT_PADDING_X: f32 = 10.0;
const INPUT_RADIUS: f32 = 12.0;
const INPUT_BORDER: f32 = 1.0;
const INPUT_FONT_SIZE: f32 = 14.0;
const INPUT_LINE_HEIGHT: f32 = 20.0;
pub(super) const INPUT_FOCUS_OFFSET: f32 = 1.0;
const INPUT_FONT: TextStyle = TextStyle::new(INPUT_FONT_SIZE, 400.0).lh(INPUT_LINE_HEIGHT);

pub(super) struct PlaylistShelf {
    pub(super) selected: Option<PlaylistId>,
    pub(super) naming: bool,
    pub(super) new_name: TextEdit,
}

impl PlaylistShelf {
    pub(super) fn new() -> Self {
        Self {
            selected: None,
            naming: false,
            new_name: TextEdit::default(),
        }
    }
}

pub(super) fn entry_id(position: usize) -> String {
    format!("{ENTRY_ID_PREFIX}-{position}")
}

pub(super) fn render(shell: &Shell, theme: &ActiveTheme, scale: f32, immersion: Immersion) -> El {
    let Some(browser) = shell.browser() else {
        return col();
    };
    let state = &browser.playlist_shelf;
    let owner = browser.id;
    let area = CoverArea::owned(COVER_AREA, owner.value());
    let visible: Vec<CoverArtId> = browser
        .playlists
        .entries
        .iter()
        .filter(|playlist| {
            !shell
                .custom_covers
                .as_ref()
                .is_some_and(|covers| covers.has_custom(&playlist.id))
        })
        .flat_map(|playlist| browser.playlists.covers_of(playlist))
        .cloned()
        .collect();
    let mut entries = col().w_full().gap(ENTRY_GAP);
    for (position, playlist) in browser.playlists.entries.iter().enumerate() {
        let selected = state.selected.as_ref() == Some(&playlist.id);
        let count_color = if selected {
            mix(
                theme.palette.muted_text,
                theme.palette.text,
                immersion.level(),
            )
        } else {
            theme.palette.muted_text
        };
        let look = EntryLook {
            selected,
            count_color,
            scale,
        };
        entries = entries.child(entry(shell, position, playlist, look, theme));
    }
    let visible_set: HashSet<CoverArtId> = visible.iter().cloned().collect();
    let entries = entries
        .key(format!("{SHELF_COVERS_KEY}-{}", cover_key(&visible)))
        .on_mount(move |shell: &mut Shell, _| {
            if let Some(browser) = shell.browser_owned_mut(owner) {
                browser.covers.show(area, visible_set.clone());
            }
        })
        .on_unmount(move |shell: &mut Shell, _| {
            if let Some(browser) = shell.browser_owned_mut(owner) {
                browser.covers.hide(area);
            }
        });
    let mode = shell.sidebar_mode();
    let mut list = col().w_full().gap(ENTRY_GAP).child(
        col()
            .w_full()
            .animated_height_auto(!mode.is_compact(), rail::slide())
            .children((!mode.is_compact()).then(|| header(theme, scale))),
    );
    if mode.is_compact() && !browser.playlists.entries.is_empty() {
        list = list.child(divider(theme));
    }
    if state.naming {
        list = list.child(name_field(browser, theme));
    }
    list.child(entries)
}

fn divider(theme: &ActiveTheme) -> El {
    el().h(DIVIDER_HEIGHT)
        .mx(ENTRY_PADDING_X)
        .mb(SECTION_LABEL_GAP)
        .fill(theme.palette.border.into())
}

fn header(theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    row()
        .w_full()
        .pl(ENTRY_PADDING_X)
        .pb(SECTION_LABEL_GAP)
        .items_center()
        .justify_between()
        .child(
            text(SECTION_LABEL)
                .font(gpui_text_style(SECTION_LABEL_SIZE, 400.0, scale))
                .color(palette.muted_text.into()),
        )
        .child(
            button_press(hoverable(row(), palette))
                .key(NEW_PLAYLIST_ID)
                .size(NEW_PLAYLIST_SIZE, NEW_PLAYLIST_SIZE)
                .shrink_by(0.0)
                .center()
                .radius(NEW_PLAYLIST_RADIUS)
                .cursor(Cursor::Pointer)
                .motion(Spring::NONE)
                .focusable(true)
                .keyboard_focus_only()
                .preserve_focus_on_press(true)
                .tab_always(true)
                .press_on_return()
                .focus_ring(FOCUS_RING_WIDTH, 0.0, theme.focus_ring().into())
                .role("button")
                .on_press(|shell: &mut Shell, tx: &mut Tx| shell.start_playlist_naming(tx))
                .child(icon(IconName::Add.icon(), NEW_PLAYLIST_ICON).color(palette.text.into()))
                .label(NEW_PLAYLIST_LABEL)
                .help(NEW_PLAYLIST_LABEL),
        )
}

fn name_field(browser: &super::library::Browser, theme: &ActiveTheme) -> El {
    let colors = theme.input_colors();
    text_field_opt(
        &browser.playlist_shelf.new_name,
        INPUT_FONT,
        NEW_PLAYLIST_PLACEHOLDER,
        playlist_name_lens,
    )
    .key(NEW_PLAYLIST_NAME_ID)
    .placeholder(NEW_PLAYLIST_PLACEHOLDER, colors.placeholder.into())
    .w_full()
    .h(INPUT_HEIGHT)
    .px(INPUT_PADDING_X)
    .align_y(Align::Center)
    .fill(colors.background.into())
    .border_layout()
    .border(INPUT_BORDER, colors.border.into())
    .radius(INPUT_RADIUS)
    .color(colors.foreground.into())
    .motion(Spring::NONE)
    .focus_border(colors.ring.into())
    .focus_ring(
        FOCUS_RING_WIDTH,
        INPUT_FOCUS_OFFSET,
        theme.focus_ring().into(),
    )
    .focus_ring_always()
    .on_submit(|shell: &mut Shell, tx: &mut Tx| shell.submit_playlist_name(tx))
    .on_key_preview(playlist_name_keys)
    .on_focus_change(|shell: &mut Shell, focused, _| {
        if !focused {
            shell.playlist_name_lost_focus();
        }
    })
}

fn playlist_name_lens(shell: &mut Shell) -> Option<&mut TextEdit> {
    Some(&mut shell.browser_mut()?.playlist_shelf.new_name)
}

fn playlist_name_keys(shell: &mut Shell, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.key == Key::Escape && event.mods == Mods::NONE {
        shell.cancel_playlist_naming(tx);
        true
    } else {
        false
    }
}

#[derive(Debug, Clone, Copy)]
struct EntryLook {
    selected: bool,
    count_color: Rgba,
    scale: f32,
}

fn entry(
    shell: &Shell,
    position: usize,
    playlist: &Playlist,
    look: EntryLook,
    theme: &ActiveTheme,
) -> El {
    let palette = &theme.palette;
    let EntryLook {
        selected,
        count_color,
        scale,
    } = look;
    let noun = if playlist.track_count == 1 {
        SONG_SINGULAR
    } else {
        SONG_PLURAL
    };
    let count = format!("{} {noun}", playlist.track_count);
    let id = playlist.id.clone();
    let mode = shell.sidebar_mode();
    let key = entry_id(position);
    let cover = rail::icon_slot(
        &key,
        mode,
        THUMB_SIZE,
        ENTRY_PADDING_X,
        entry_cover(shell, playlist, theme),
    );
    let element = row()
        .key(key)
        .w_full()
        .px(ENTRY_PADDING_X)
        .py(ENTRY_PADDING_Y)
        .items_center()
        .gap(THUMB_GAP)
        .radius(ENTRY_RADIUS)
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .on_press(move |shell: &mut Shell, tx: &mut Tx| shell.open_playlist(id.clone(), tx))
        .child(cover)
        .children((!mode.is_compact()).then(|| {
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    truncated_text(&playlist.name).font(gpui_text_style(NAME_SIZE, 400.0, scale)),
                )
                .child(
                    text(count)
                        .truncate()
                        .font(gpui_text_style(COUNT_SIZE, 400.0, scale))
                        .color(count_color.into()),
                )
        }));
    let element = rail::named(element, mode, &playlist.name);
    if selected {
        outline_selected(element.fill(palette.selected_background.into()), palette)
    } else {
        hoverable(element, palette)
    }
}

fn entry_cover(shell: &Shell, playlist: &Playlist, theme: &ActiveTheme) -> El {
    let palette = &theme.palette;
    let inner = if let Some(image) = shell
        .custom_covers
        .as_ref()
        .and_then(|covers| covers.image(&playlist.id))
    {
        cover_image(image, IconName::Playlist, THUMB_SIZE, palette)
    } else {
        let covers = shell
            .browser()
            .map_or(&[][..], |browser| browser.playlists.covers_of(playlist));
        playlist_mosaic::render(shell, covers, THUMB_SIZE, THUMB_RADIUS, palette)
    };
    let id = playlist.id.clone();
    row()
        .key(format!("{COVER_ID_PREFIX}-{}", playlist.id.as_ref()))
        .size(THUMB_SIZE, THUMB_SIZE)
        .shrink_by(0.0)
        .on_mount(move |shell: &mut Shell, _| shell.request_playlist_cover(&id))
        .child(inner)
}

impl Shell {
    pub(super) fn start_playlist_naming(&mut self, tx: &mut Tx) {
        let Some(browser) = self.browser_mut() else {
            return;
        };
        browser.playlist_shelf.naming = true;
        tx.focus(NEW_PLAYLIST_NAME_ID, false);
    }

    pub(super) fn cancel_playlist_naming(&mut self, tx: &mut Tx) {
        self.stop_playlist_naming();
        tx.blur();
    }

    pub(super) fn submit_playlist_name(&mut self, tx: &mut Tx) {
        let Some(name) = self.browser_mut().map(|browser| {
            let name = browser.playlist_shelf.new_name.text.trim().to_owned();
            browser.playlist_shelf.naming = false;
            browser.playlist_shelf.new_name.clear();
            name
        }) else {
            return;
        };
        tx.blur();
        if name.is_empty() {
            return;
        }
        self.create_playlist(name);
    }

    pub(super) fn playlist_name_lost_focus(&mut self) {
        self.stop_playlist_naming();
    }

    fn stop_playlist_naming(&mut self) {
        let Some(browser) = self.browser_mut() else {
            return;
        };
        browser.playlist_shelf.naming = false;
        browser.playlist_shelf.new_name.clear();
    }

    pub(super) fn request_playlist_cover(&mut self, playlist: &PlaylistId) {
        let Some(covers) = &mut self.custom_covers else {
            return;
        };
        covers.cover(playlist);
    }
}

#[cfg(test)]
mod tests;
