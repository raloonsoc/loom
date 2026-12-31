use loom_domain::{Favorite, Playlist};
use rune::{Cursor, Cx, El, ScrollSpec, Spring, Transition, Tx, col, el, icon, row, text};

use super::keys::menu_keys;
use super::{MenuCommand, MenuPage, MenuTarget, OpenMenu, Subject};
use crate::keymap::APP_SHELL_CONTEXT;
use crate::shell::Shell;
use crate::shell::cover_thumb::thumbnail;
use crate::theme::gpui_text_style;
use crate::visual::hoverable;
use crate::visual::{EDGE_FADE, fade_edges};
use crate::{ActiveTheme, IconName, Palette, glass_surface, menu_entrance};

pub(in crate::shell) const MENU_KEY: &str = "action-menu";
const FRAME_KEY: &str = "action-menu-frame";
const BACK_KEY: &str = "action-menu-back";
pub(super) const COMMAND_PREFIX: &str = "action-menu-command";
pub(super) const PLAYLIST_PREFIX: &str = "action-menu-playlist";
const ACTIONS_SECTION: &str = "Actions";
const PLAYLISTS_SECTION: &str = "Playlists";
const SONG_SINGULAR: &str = "song";
const SONG_PLURAL: &str = "songs";
const NO_PLAYLISTS: &str = "No playlists yet";
const SUBTITLE_SEPARATOR: &str = " · ";
const MARGIN: f32 = 8.0;
const WIDTH: f32 = 272.0;
const RADIUS: f32 = 20.0;
const PADDING: f32 = 8.0;
const BORDER: f32 = 1.0;
const HEADER_PADDING: f32 = 8.0;
const HEADER_GAP: f32 = 10.0;
const HEADER_COVER: f32 = 40.0;
const TITLE_SIZE: f32 = 13.0;
const SUBTITLE_SIZE: f32 = 12.0;
const DIVIDER_HEIGHT: f32 = 1.0;
const DIVIDER_Y: f32 = 4.0;
const DIVIDER_X: f32 = 8.0;
const SECTION_SIZE: f32 = 12.0;

const SECTION_TOP: f32 = 6.0;
const SECTION_BOTTOM: f32 = 4.0;
const ROW_HEIGHT: f32 = 32.0;
const PLAYLIST_HEIGHT: f32 = 40.0;
const ROW_RADIUS: f32 = 12.0;
const ROW_PADDING: f32 = 8.0;
const ROW_GAP: f32 = 10.0;
const ICON_SIZE: f32 = 16.0;
const CHEVRON_SIZE: f32 = 14.0;
const LABEL_SIZE: f32 = 13.0;
const CAP_SIZE: f32 = 10.0;
const CAP_HEIGHT: f32 = 18.0;
const CAP_PADDING: f32 = 5.0;
const CAP_RADIUS: f32 = 7.0;
const TRAILING_GAP: f32 = 6.0;
const PLAYLIST_THUMB: f32 = 28.0;
const PLAYLIST_MAX_HEIGHT: f32 = 320.0;
const COUNT_SIZE: f32 = 11.0;
const MEDIUM: f32 = 500.0;
const REGULAR: f32 = 400.0;
const SEMIBOLD: f32 = 600.0;
const DIVIDER_EXTENT: f32 = DIVIDER_HEIGHT + DIVIDER_Y * 2.0;
const HEADER_EXTENT: f32 = HEADER_COVER + HEADER_PADDING * 2.0 + DIVIDER_EXTENT;

const FRAME_EXTENT: f32 = (PADDING + BORDER) * 2.0;

pub(in crate::shell) fn render(shell: &Shell, cx: &Cx<Shell>, theme: &ActiveTheme) -> Option<El> {
    let menu = shell.current_menu()?;
    let browser = shell.browser_owned(menu.owner)?;
    let playlists = &browser.playlists.entries;
    let commands = menu.subject.commands(browser.extras.shares.available());
    let palette = &theme.on_glass().palette;
    let scale = cx.env().scale;
    let body_height = match menu.page {
        MenuPage::Actions => {
            count(commands.len()) * ROW_HEIGHT
                + if commands
                    .last()
                    .is_some_and(|command| command.is_destructive())
                {
                    DIVIDER_EXTENT
                } else {
                    0.0
                }
        }
        MenuPage::Playlists => ROW_HEIGHT + playlist_list_height(playlists.len()),
    };
    let (width, height) = cx.window_size();
    let w = WIDTH.min((width - MARGIN * 2.0).max(0.0));
    let h = (FRAME_EXTENT + HEADER_EXTENT + section_height(scale) + body_height)
        .min((height - MARGIN * 2.0).max(0.0));
    let left = clamp(menu.at.0, width, w);
    let top = clamp(menu.at.1, height, h);
    let body = match menu.page {
        MenuPage::Actions => {
            let favorite = match &menu.subject {
                Subject::Music(target) => shell.menu_favorite(target),
                Subject::Playlist(_) => Favorite::Unstarred,
            };
            col()
                .child(section(ACTIONS_SECTION, palette, scale))
                .children(commands.iter().enumerate().flat_map(|(index, command)| {
                    command
                        .is_destructive()
                        .then(|| divider(palette))
                        .into_iter()
                        .chain(std::iter::once(command_row(
                            menu, index, *command, favorite, palette, scale,
                        )))
                }))
        }
        MenuPage::Playlists => playlists_body(shell, menu, playlists, palette, scale),
    };
    let panel = col()
        .key(MENU_KEY)
        .key_context(APP_SHELL_CONTEXT)
        .role("menu")
        .w_full()
        .h_full()
        .px(PADDING)
        .py(PADDING)
        .focusable(true)
        .modal(true, Shell::close_action_menu)
        .modal_secondary_repost(true)
        .on_key_preview(menu_keys)
        .child(
            fade_edges(
                palette,
                col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    .child(header(shell, &menu.subject, palette, scale))
                    .child(divider(palette))
                    .child(body),
            )
            .scroll_margin(EDGE_FADE),
        );
    let panel = super::super::shell_keys(panel);
    let panel = col()
        .key(FRAME_KEY)
        .motion(Spring::NONE)
        .transition(Transition::none())
        .child(menu_entrance(glass_surface(panel, RADIUS, theme)))
        .absolute(left, top)
        .w(w)
        .h(h);
    Some(panel)
}

fn count(value: usize) -> f32 {
    f32::from(u16::try_from(value).unwrap_or(u16::MAX))
}

fn clamp(pointer: f32, viewport: f32, extent: f32) -> f32 {
    let margin = MARGIN.min(viewport * 0.5);
    pointer.clamp(margin, (viewport - margin - extent).max(margin))
}

fn playlist_list_height(count_rows: usize) -> f32 {
    if count_rows == 0 {
        ROW_HEIGHT
    } else {
        (count(count_rows) * PLAYLIST_HEIGHT).min(PLAYLIST_MAX_HEIGHT)
    }
}

fn label(value: impl Into<String>, size: f32, weight: f32, scale: f32) -> El {
    text(value.into()).font(gpui_text_style(size, weight, scale))
}

fn header(shell: &Shell, subject: &Subject, palette: &Palette, scale: f32) -> El {
    let (title, parts, placeholder) = match subject {
        Subject::Music(MenuTarget::Track { track, .. }) => (
            track.title.as_str(),
            [track.artists.display.clone(), track.album.clone()],
            IconName::MusicNote,
        ),
        Subject::Music(MenuTarget::Album(album)) => (
            album.name.as_str(),
            [
                album.artists.display.clone(),
                album.year.map(|year| year.to_string()),
            ],
            IconName::Album,
        ),
        Subject::Playlist(target) => (
            target.playlist.name.as_str(),
            [Some(songs(target.playlist.track_count)), None],
            IconName::Playlist,
        ),
    };
    let subtitle = parts
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(SUBTITLE_SEPARATOR);
    let mut details = col()
        .grow(1.0)
        .min_w(0.0)
        .child(label(title, TITLE_SIZE, SEMIBOLD, scale).truncate());
    if !subtitle.is_empty() {
        details = details.child(
            label(subtitle, SUBTITLE_SIZE, REGULAR, scale)
                .truncate()
                .color(palette.muted_text.into()),
        );
    }
    row()
        .w_full()
        .h(HEADER_COVER + HEADER_PADDING * 2.0)
        .shrink_by(0.0)
        .px(HEADER_PADDING)
        .py(HEADER_PADDING)
        .items_center()
        .gap(HEADER_GAP)
        .child(thumbnail(
            shell,
            subject.cover_art(),
            placeholder,
            HEADER_COVER,
            palette,
        ))
        .child(details)
}

fn songs(count: u32) -> String {
    let noun = if count == 1 {
        SONG_SINGULAR
    } else {
        SONG_PLURAL
    };
    format!("{count} {noun}")
}

fn divider(palette: &Palette) -> El {
    el().h(DIVIDER_HEIGHT)
        .shrink_by(0.0)
        .mx(DIVIDER_X)
        .my(DIVIDER_Y)
        .fill(palette.border.into())
}

fn section_height(scale: f32) -> f32 {
    SECTION_TOP + gpui_text_style(SECTION_SIZE, MEDIUM, scale).line_height + SECTION_BOTTOM
}

fn section(name: &'static str, palette: &Palette, scale: f32) -> El {
    row()
        .h(section_height(scale))
        .shrink_by(0.0)
        .pt(SECTION_TOP)
        .pb(SECTION_BOTTOM)
        .px(ROW_PADDING)
        .child(label(name, SECTION_SIZE, MEDIUM, scale).color(palette.muted_text.into()))
}

fn choice_row(index: usize, highlighted: Option<usize>, height: f32, palette: &Palette) -> El {
    let mut item = row()
        .w_full()
        .h(height)
        .shrink_by(0.0)
        .px(ROW_PADDING)
        .gap(ROW_GAP)
        .items_center()
        .radius(ROW_RADIUS)
        .motion(Spring::NONE)
        .cursor(Cursor::Pointer)
        .preserve_focus_on_press(true)
        .on_hover(move |shell: &mut Shell| {
            if let Some(menu) = &mut shell.action_menu {
                menu.highlighted = Some(index);
            }
        });
    if highlighted == Some(index) {
        item = item.fill(palette.hover_background.into());
    }
    item
}

fn command_row(
    menu: &OpenMenu,
    index: usize,
    command: MenuCommand,
    favorite: Favorite,
    palette: &Palette,
    scale: f32,
) -> El {
    let (tint, foreground) = if command.is_destructive() {
        (palette.danger_text, palette.danger_text)
    } else {
        (palette.muted_text, palette.text)
    };
    let mut trailing = row().items_center().gap(TRAILING_GAP).shrink_by(0.0).child(
        row()
            .h(CAP_HEIGHT)
            .min_w(CAP_HEIGHT)
            .px(CAP_PADDING)
            .items_center()
            .justify_center()
            .radius(CAP_RADIUS)
            .border_layout()
            .border(BORDER, palette.border.into())
            .child(
                label(command.key().cap, CAP_SIZE, REGULAR, scale).color(palette.muted_text.into()),
            ),
    );
    if command == MenuCommand::AddToPlaylist {
        trailing =
            trailing.child(icon(IconName::ChevronRight.icon(), CHEVRON_SIZE).color(tint.into()));
    }
    choice_row(index, menu.highlighted, ROW_HEIGHT, palette)
        .key(format!("{COMMAND_PREFIX}-{index}"))
        .role("menuitem")
        .on_press(move |shell: &mut Shell, tx: &mut Tx| shell.run_menu_command(command, tx))
        .focusable(false)
        .child(
            icon(command.icon(favorite).icon(), ICON_SIZE)
                .color(tint.into())
                .shrink_by(0.0),
        )
        .child(
            label(command.label(favorite), LABEL_SIZE, REGULAR, scale)
                .grow(1.0)
                .min_w(0.0)
                .truncate()
                .color(foreground.into()),
        )
        .child(trailing)
}

fn playlists_body(
    shell: &Shell,
    menu: &OpenMenu,
    playlists: &[Playlist],
    palette: &Palette,
    scale: f32,
) -> El {
    let back = hoverable(row(), palette)
        .key(BACK_KEY)
        .role("menuitem")
        .w_full()
        .h(ROW_HEIGHT)
        .shrink_by(0.0)
        .px(ROW_PADDING)
        .gap(ROW_GAP)
        .items_center()
        .radius(ROW_RADIUS)
        .motion(Spring::NONE)
        .cursor(Cursor::Pointer)
        .preserve_focus_on_press(true)
        .on_press(|shell: &mut Shell, _: &mut Tx| shell.menu_back())
        .focusable(false)
        .child(icon(IconName::ChevronLeft.icon(), ICON_SIZE).color(palette.muted_text.into()))
        .child(
            label(
                super::commands::ADD_TO_PLAYLIST_LABEL,
                LABEL_SIZE,
                SEMIBOLD,
                scale,
            )
            .truncate(),
        );
    let list = if playlists.is_empty() {
        row()
            .h(ROW_HEIGHT)
            .shrink_by(0.0)
            .px(ROW_PADDING)
            .items_center()
            .child(label(NO_PLAYLISTS, LABEL_SIZE, REGULAR, scale).color(palette.muted_text.into()))
    } else {
        fade_edges(
            palette,
            col()
                .h(playlist_list_height(playlists.len()))
                .shrink_by(0.0)
                .scroll(ScrollSpec::default())
                .children(playlists.iter().enumerate().map(|(index, playlist)| {
                    let id = playlist.id.clone();
                    choice_row(index, menu.highlighted, PLAYLIST_HEIGHT, palette)
                        .key(format!("{PLAYLIST_PREFIX}-{index}"))
                        .role("menuitem")
                        .on_press(move |shell: &mut Shell, _: &mut Tx| {
                            shell.add_to_menu_playlist(id.clone());
                        })
                        .focusable(false)
                        .child(thumbnail(
                            shell,
                            playlist.cover_art.as_ref(),
                            IconName::Playlist,
                            PLAYLIST_THUMB,
                            palette,
                        ))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    label(playlist.name.clone(), LABEL_SIZE, REGULAR, scale)
                                        .truncate(),
                                )
                                .child(
                                    label(songs(playlist.track_count), COUNT_SIZE, REGULAR, scale)
                                        .color(palette.muted_text.into()),
                                ),
                        )
                })),
        )
        .scroll_margin(EDGE_FADE)
    };
    col()
        .child(back)
        .child(section(PLAYLISTS_SECTION, palette, scale))
        .child(list)
}
