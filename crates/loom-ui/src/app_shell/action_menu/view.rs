use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, anchored,
    deferred, div, px, svg,
};
use loom_domain::{Favorite, Playlist};

use super::commands::ADD_TO_PLAYLIST_LABEL;
use super::{ActionMenu, MenuCommand, MenuPage, MenuTarget, OpenMenu};
use crate::app_shell::album_tile::{TileShape, render_cover};
use crate::app_shell::entrance::{MENU_RISE, entrance};
use crate::app_shell::glass::glass_surface;
use crate::assets::IconName;
use crate::keymap::{
    ACTION_MENU_CONTEXT, MenuAddToPlaylist, MenuAddToQueue, MenuBack, MenuConfirm, MenuDown,
    MenuFavorite, MenuGoToAlbum, MenuGoToArtist, MenuKey, MenuPlay, MenuPlayNext, MenuRemove,
    MenuShare, MenuStartMix, MenuUp,
};
use crate::theme::palette;

const MENU_ENTRANCE_ID: &str = "action-menu-entrance";
pub(in crate::app_shell) const ACTION_MENU_ID: &str = "action-menu";
pub(in crate::app_shell) const BACK_ROW_ID: &str = "action-menu-back";
const COMMAND_ROW_PREFIX: &str = "action-menu-command";
const PLAYLIST_ROW_PREFIX: &str = "action-menu-playlist";
const PLAYLIST_LIST_ID: &str = "action-menu-playlists";
const ACTIONS_SECTION: &str = "ACTIONS";
const PLAYLISTS_SECTION: &str = "PLAYLISTS";
const NO_PLAYLISTS_LABEL: &str = "No playlists yet";
const SUBTITLE_SEPARATOR: &str = " · ";
const SONG_SINGULAR: &str = "song";
const SONG_PLURAL: &str = "songs";

const MENU_PRIORITY: usize = 1;
const WINDOW_MARGIN: f32 = 8.0;
const MENU_WIDTH: f32 = 272.0;
const MENU_RADIUS: f32 = 14.0;
const MENU_PADDING: f32 = 6.0;
const HEADER_PADDING: f32 = 8.0;
const HEADER_GAP: f32 = 10.0;
const HEADER_COVER: f32 = 40.0;
const TITLE_SIZE: f32 = 13.0;
const SUBTITLE_SIZE: f32 = 12.0;
const DIVIDER_HEIGHT: f32 = 1.0;
const DIVIDER_MARGIN_Y: f32 = 4.0;
const DIVIDER_MARGIN_X: f32 = 8.0;
const SECTION_SIZE: f32 = 10.0;
const SECTION_TOP: f32 = 6.0;
const SECTION_BOTTOM: f32 = 4.0;
const ROW_HEIGHT: f32 = 32.0;
const PLAYLIST_ROW_HEIGHT: f32 = 40.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_PADDING_X: f32 = 8.0;
const ROW_GAP: f32 = 10.0;
const ICON_SIZE: f32 = 16.0;
const CHEVRON_SIZE: f32 = 14.0;
const LABEL_SIZE: f32 = 13.0;
const CAP_SIZE: f32 = 10.0;
const CAP_HEIGHT: f32 = 18.0;
const CAP_PADDING_X: f32 = 5.0;
const CAP_RADIUS: f32 = 4.0;
const TRAILING_GAP: f32 = 6.0;
const PLAYLIST_THUMB: f32 = 28.0;
const PLAYLIST_LIST_MAX_HEIGHT: f32 = 320.0;
const COUNT_SIZE: f32 = 11.0;

pub(in crate::app_shell) fn command_row_id(position: usize) -> ElementId {
    (COMMAND_ROW_PREFIX, position).into()
}

pub(in crate::app_shell) fn playlist_row_id(position: usize) -> ElementId {
    (PLAYLIST_ROW_PREFIX, position).into()
}

fn song_count(playlist: &Playlist) -> SharedString {
    let noun = if playlist.track_count == 1 {
        SONG_SINGULAR
    } else {
        SONG_PLURAL
    };
    format!("{} {noun}", playlist.track_count).into()
}

fn header_text(target: &MenuTarget) -> (SharedString, SharedString) {
    let (title, parts) = match target {
        MenuTarget::Track { track, .. } => (
            track.title.clone(),
            vec![track.artists.display.clone(), track.album.clone()],
        ),
        MenuTarget::Album(album) => (
            album.name.clone(),
            vec![
                album.artists.display.clone(),
                album.year.map(|year| year.to_string()),
            ],
        ),
    };
    let subtitle = parts
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(SUBTITLE_SEPARATOR);
    (title.into(), subtitle.into())
}

impl ActionMenu {
    fn render_panel(&self, open: &OpenMenu, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let header = self.render_header(&open.target, cx);
        let body = match open.page {
            MenuPage::Actions => self.render_actions(open, cx),
            MenuPage::Playlists => self.render_playlists(open, cx),
        };
        let panel = div()
            .id(ACTION_MENU_ID)
            .test_support()
            .key_context(ACTION_MENU_CONTEXT)
            .track_focus(&self.focus_handle)
            .occlude()
            .w(px(MENU_WIDTH))
            .p(px(MENU_PADDING))
            .flex()
            .flex_col()
            .text_color(palette(cx).text)
            .on_mouse_down_out(cx.listener(|menu, _, _, cx| menu.close(cx)))
            .on_action(cx.listener(|menu, _: &MenuUp, _, cx| menu.move_highlight(-1, cx)))
            .on_action(cx.listener(|menu, _: &MenuDown, _, cx| menu.move_highlight(1, cx)))
            .on_action(cx.listener(|menu, _: &MenuConfirm, window, cx| menu.confirm(window, cx)))
            .on_action(cx.listener(|menu, _: &MenuBack, _, cx| menu.back(cx)))
            .on_action(cx.listener(|menu, _: &MenuPlay, window, cx| {
                menu.run(MenuCommand::Play, window, cx);
            }))
            .on_action(cx.listener(|menu, _: &MenuPlayNext, window, cx| {
                menu.run(MenuCommand::PlayNext, window, cx);
            }))
            .on_action(cx.listener(|menu, _: &MenuAddToQueue, window, cx| {
                menu.run(MenuCommand::AddToQueue, window, cx);
            }))
            .on_action(cx.listener(|menu, _: &MenuAddToPlaylist, window, cx| {
                menu.run(MenuCommand::AddToPlaylist, window, cx);
            }))
            .on_action(cx.listener(|menu, _: &MenuFavorite, window, cx| {
                menu.run(MenuCommand::Favorite, window, cx);
            }))
            .on_action(cx.listener(|menu, _: &MenuGoToAlbum, window, cx| {
                menu.run(MenuCommand::GoToAlbum, window, cx);
            }))
            .on_action(cx.listener(|menu, _: &MenuGoToArtist, window, cx| {
                menu.run(MenuCommand::GoToArtist, window, cx);
            }))
            .on_action(cx.listener(|menu, _: &MenuStartMix, window, cx| {
                menu.run(MenuCommand::StartMix, window, cx);
            }))
            .on_action(cx.listener(|menu, _: &MenuShare, window, cx| {
                menu.run(MenuCommand::Share, window, cx);
            }))
            .on_action(cx.listener(|menu, _: &MenuRemove, window, cx| {
                menu.run(MenuCommand::RemoveFromPlaylist, window, cx);
            }))
            .child(header)
            .child(render_divider(cx))
            .child(body);
        glass_surface(panel, MENU_RADIUS, cx)
    }

    fn render_header(&self, target: &MenuTarget, cx: &mut Context<Self>) -> AnyElement {
        let cover = target
            .cover_art()
            .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)));
        let placeholder = match target {
            MenuTarget::Track { .. } => IconName::MusicNote,
            MenuTarget::Album(_) => IconName::Album,
        };
        let (title, subtitle) = header_text(target);
        div()
            .p(px(HEADER_PADDING))
            .flex()
            .items_center()
            .gap(px(HEADER_GAP))
            .child(render_cover(
                cover,
                placeholder,
                px(HEADER_COVER),
                TileShape::Square,
                cx,
            ))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(TITLE_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(title),
                    )
                    .when(!subtitle.is_empty(), |text| {
                        text.child(
                            div()
                                .text_size(px(SUBTITLE_SIZE))
                                .text_color(palette(cx).muted_text)
                                .truncate()
                                .child(subtitle),
                        )
                    }),
            )
            .into_any_element()
    }

    fn render_actions(&self, open: &OpenMenu, cx: &Context<Self>) -> AnyElement {
        let favorite = self.favorite_of(&open.target);
        let rows = MenuCommand::available(&open.target, self.sharing)
            .into_iter()
            .enumerate()
            .flat_map(|(position, command)| {
                let divider = command.is_destructive().then(|| render_divider(cx));
                let row = Self::render_command(
                    position,
                    command,
                    favorite,
                    open.highlighted == Some(position),
                    cx,
                );
                divider.into_iter().chain(std::iter::once(row))
            })
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .child(render_section(ACTIONS_SECTION, cx))
            .children(rows)
            .into_any_element()
    }

    fn render_command(
        position: usize,
        command: MenuCommand,
        favorite: Favorite,
        highlighted: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let tint = if command.is_destructive() {
            palette(cx).danger_text
        } else {
            palette(cx).muted_text
        };
        let opens_page = command == MenuCommand::AddToPlaylist;
        render_row(position, highlighted, ROW_HEIGHT, command_row_id, cx)
            .on_click(cx.listener(move |menu, _, window, cx| menu.run(command, window, cx)))
            .child(
                svg()
                    .path(command.icon(favorite).path())
                    .size(px(ICON_SIZE))
                    .flex_none()
                    .text_color(tint),
            )
            .child(
                div()
                    .flex_1()
                    .text_size(px(LABEL_SIZE))
                    .when(command.is_destructive(), |label| {
                        label.text_color(palette(cx).danger_text)
                    })
                    .child(command.label(favorite)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(TRAILING_GAP))
                    .child(render_key_cap(command.key(), cx))
                    .when(opens_page, |trailing| {
                        trailing.child(
                            svg()
                                .path(IconName::ChevronRight.path())
                                .size(px(CHEVRON_SIZE))
                                .text_color(palette(cx).muted_text),
                        )
                    }),
            )
            .into_any_element()
    }

    fn render_playlists(&self, open: &OpenMenu, cx: &mut Context<Self>) -> AnyElement {
        let entries = self.playlists.read(cx).entries.clone();
        let rows = entries
            .iter()
            .enumerate()
            .map(|(position, playlist)| {
                self.render_playlist(position, playlist, open.highlighted == Some(position), cx)
            })
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .id(BACK_ROW_ID)
                    .test_support()
                    .h(px(ROW_HEIGHT))
                    .px(px(ROW_PADDING_X))
                    .flex()
                    .items_center()
                    .gap(px(ROW_GAP))
                    .rounded(px(ROW_RADIUS))
                    .cursor_pointer()
                    .hover(|row| row.bg(palette(cx).hover_background))
                    .on_click(cx.listener(|menu, _, _, cx| menu.back(cx)))
                    .child(
                        svg()
                            .path(IconName::ChevronLeft.path())
                            .size(px(ICON_SIZE))
                            .text_color(palette(cx).muted_text),
                    )
                    .child(
                        div()
                            .text_size(px(LABEL_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(ADD_TO_PLAYLIST_LABEL),
                    ),
            )
            .child(render_section(PLAYLISTS_SECTION, cx))
            .map(|page| {
                if rows.is_empty() {
                    page.child(
                        div()
                            .px(px(ROW_PADDING_X))
                            .h(px(ROW_HEIGHT))
                            .flex()
                            .items_center()
                            .text_size(px(LABEL_SIZE))
                            .text_color(palette(cx).muted_text)
                            .child(NO_PLAYLISTS_LABEL),
                    )
                } else {
                    page.child(
                        div()
                            .id(PLAYLIST_LIST_ID)
                            .max_h(px(PLAYLIST_LIST_MAX_HEIGHT))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .children(rows),
                    )
                }
            })
            .into_any_element()
    }

    fn render_playlist(
        &self,
        position: usize,
        playlist: &Playlist,
        highlighted: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let cover = playlist
            .cover_art
            .as_ref()
            .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)));
        let id = playlist.id.clone();
        render_row(
            position,
            highlighted,
            PLAYLIST_ROW_HEIGHT,
            playlist_row_id,
            cx,
        )
        .on_click(cx.listener(move |menu, _, _, cx| menu.add_to_playlist(id.clone(), cx)))
        .child(render_cover(
            cover,
            IconName::Playlist,
            px(PLAYLIST_THUMB),
            TileShape::Square,
            cx,
        ))
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(LABEL_SIZE))
                        .truncate()
                        .child(playlist.name.clone()),
                )
                .child(
                    div()
                        .text_size(px(COUNT_SIZE))
                        .text_color(palette(cx).muted_text)
                        .child(song_count(playlist)),
                ),
        )
        .into_any_element()
    }
}

fn render_row(
    position: usize,
    highlighted: bool,
    height: f32,
    id: fn(usize) -> ElementId,
    cx: &Context<ActionMenu>,
) -> impl StatefulInteractiveElement + ParentElement + IntoElement + use<> {
    div()
        .id(id(position))
        .test_support()
        .h(px(height))
        .px(px(ROW_PADDING_X))
        .flex()
        .items_center()
        .gap(px(ROW_GAP))
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .when(highlighted, |row| row.bg(palette(cx).hover_background))
        .on_hover(cx.listener(move |menu, hovered: &bool, _, cx| {
            if *hovered {
                menu.highlight(position, cx);
            }
        }))
}

fn render_section(label: &'static str, cx: &Context<ActionMenu>) -> impl IntoElement {
    div()
        .px(px(ROW_PADDING_X))
        .pt(px(SECTION_TOP))
        .pb(px(SECTION_BOTTOM))
        .text_size(px(SECTION_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(palette(cx).muted_text)
        .child(label)
}

fn render_divider(cx: &Context<ActionMenu>) -> AnyElement {
    div()
        .h(px(DIVIDER_HEIGHT))
        .mx(px(DIVIDER_MARGIN_X))
        .my(px(DIVIDER_MARGIN_Y))
        .bg(palette(cx).border)
        .into_any_element()
}

fn render_key_cap(key: MenuKey, cx: &Context<ActionMenu>) -> impl IntoElement {
    div()
        .h(px(CAP_HEIGHT))
        .min_w(px(CAP_HEIGHT))
        .px(px(CAP_PADDING_X))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(CAP_RADIUS))
        .border_1()
        .border_color(palette(cx).border)
        .text_size(px(CAP_SIZE))
        .text_color(palette(cx).muted_text)
        .child(key.cap)
}

impl Render for ActionMenu {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(open) = self.open.take() else {
            return div().into_any_element();
        };
        let position = open.position;
        let panel = self.render_panel(&open, cx);
        self.open = Some(open);
        deferred(
            anchored()
                .position(position)
                .snap_to_window_with_margin(px(WINDOW_MARGIN))
                .child(entrance(
                    MENU_ENTRANCE_ID,
                    div().child(panel),
                    MENU_RISE,
                    Styled::pt,
                    cx,
                )),
        )
        .with_priority(MENU_PRIORITY)
        .into_any_element()
    }
}
