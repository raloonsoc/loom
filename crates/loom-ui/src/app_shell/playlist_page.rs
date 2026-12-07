mod cover;

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::Icon;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, AppContext, Context, Entity, EventEmitter, FontWeight, IntoElement, ParentElement,
    Render, SharedString, Styled, Subscription, Task, Window, div, px,
};
use loom_domain::{Playlist, PlaylistDetail, PlaylistId};

use super::action_menu::ActionMenu;
use super::album_tile::OpenArtist;
use super::cover_cache::CoverCache;
use super::custom_covers::CustomCovers;
use super::page_section::render_status;
use super::player_bar::PlayerBar;
use super::playlists::{Playlists, move_entry};
use super::track_table::{RowEditing, TableEdit, TableHeight, TrackTable};
use crate::assets::IconName;
use crate::music_library::MusicLibrary;
use crate::theme::palette;

pub(super) const TRACKS_LIST_ID: &str = "playlist-track";
pub(super) const PLAY_ID: &str = "playlist-play";
pub(super) const SHUFFLE_ID: &str = "playlist-shuffle";
pub(super) const DELETE_ID: &str = "playlist-delete";
pub(super) const CONFIRM_DELETE_ID: &str = "playlist-confirm-delete";
const CANCEL_DELETE_ID: &str = "playlist-cancel-delete";
const DELETE_LABEL: &str = "Delete";
const CONFIRM_DELETE_LABEL: &str = "Delete playlist";
const CANCEL_LABEL: &str = "Cancel";
const EYEBROW: &str = "PLAYLIST";
const PLAY_LABEL: &str = "Play";
const SHUFFLE_LABEL: &str = "Shuffle";
const LOADING_LABEL: &str = "Loading playlist…";
const FAILED_LABEL: &str = "Couldn't load this playlist from the server.";
const SUMMARY_SEPARATOR: &str = " · ";
const SONG_SINGULAR: &str = "song";
const SONG_PLURAL: &str = "songs";
const MINUTES_SUFFIX: &str = "min";
const SECONDS_PER_MINUTE: u64 = 60;

const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 96.0;
const HEADER_GAP: f32 = 28.0;
const HEADER_BOTTOM: f32 = 24.0;
const EYEBROW_SIZE: f32 = 11.0;
const TITLE_SIZE: f32 = 40.0;
const SUMMARY_SIZE: f32 = 15.0;
const COMMENT_SIZE: f32 = 14.0;
const INFO_GAP: f32 = 6.0;
const ACTIONS_TOP: f32 = 12.0;
const ACTIONS_GAP: f32 = 8.0;

struct LoadedPlaylist {
    playlist: Playlist,
    summary: SharedString,
}

impl From<&PlaylistDetail> for LoadedPlaylist {
    fn from(detail: &PlaylistDetail) -> Self {
        Self {
            playlist: detail.playlist.clone(),
            summary: summary(detail).into(),
        }
    }
}

enum PlaylistState {
    Loading,
    Ready(LoadedPlaylist),
    Failed,
}

pub(super) struct PlaylistPage {
    id: PlaylistId,
    library: Arc<dyn MusicLibrary>,
    covers: Entity<CoverCache>,
    custom_covers: Option<(Entity<CustomCovers>, Subscription)>,
    playlists: Entity<Playlists>,
    pub(super) tracks: Entity<TrackTable>,
    state: PlaylistState,
    confirming_delete: bool,
    loading: Option<Task<()>>,
    _subscriptions: [Subscription; 4],
}

impl EventEmitter<OpenArtist> for PlaylistPage {}

impl PlaylistPage {
    pub(super) fn new(
        id: PlaylistId,
        library: Arc<dyn MusicLibrary>,
        covers: Entity<CoverCache>,
        player: Option<Entity<PlayerBar>>,
        playlists: Entity<Playlists>,
        menu: Entity<ActionMenu>,
        cx: &mut Context<Self>,
    ) -> Self {
        let tracks = cx.new(|cx| {
            TrackTable::new(TRACKS_LIST_ID, TableHeight::Fill, player, cx)
                .with_menu(menu, RowEditing::Playlist(id.clone()))
                .with_covers(covers.clone(), cx)
        });
        let subscriptions = [
            cx.observe(&covers, |_, _, cx| cx.notify()),
            cx.observe(&tracks, |_, _, cx| cx.notify()),
            cx.subscribe(&tracks, |_, _, OpenArtist(id), cx| {
                cx.emit(OpenArtist(id.clone()));
            }),
            cx.subscribe(&tracks, |page, _, edit: &TableEdit, cx| {
                page.edit(*edit, cx);
            }),
        ];
        let mut page = Self {
            id,
            library,
            covers,
            custom_covers: None,
            playlists,
            tracks,
            state: PlaylistState::Loading,
            confirming_delete: false,
            loading: None,
            _subscriptions: subscriptions,
        };
        page.reload(cx);
        page
    }

    pub(super) fn id(&self) -> &PlaylistId {
        &self.id
    }

    pub(super) fn edit(&self, edit: TableEdit, cx: &mut Context<Self>) {
        let id = self.id.clone();
        match edit {
            TableEdit::Remove(index) => {
                self.tracks.update(cx, |table, cx| {
                    let mut tracks = table.tracks().to_vec();
                    tracks.remove(index);
                    table.set_tracks(tracks, cx);
                });
                self.playlists
                    .update(cx, |playlists, cx| playlists.remove(id, index, cx));
            }
            TableEdit::Move { from, to } => {
                let order = self.tracks.update(cx, |table, cx| {
                    let mut tracks = table.tracks().to_vec();
                    move_entry(&mut tracks, from, to);
                    let order = tracks.iter().map(|track| track.id.clone()).collect();
                    table.set_tracks(tracks, cx);
                    order
                });
                self.playlists
                    .update(cx, |playlists, cx| playlists.reorder(id, order, cx));
            }
        }
    }

    fn set_confirming_delete(&mut self, confirming: bool, cx: &mut Context<Self>) {
        self.confirming_delete = confirming;
        cx.notify();
    }

    fn delete(&mut self, cx: &mut Context<Self>) {
        self.confirming_delete = false;
        let id = self.id.clone();
        self.playlists
            .update(cx, |playlists, cx| playlists.delete(id, cx));
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        let (library, id) = (Arc::clone(&self.library), self.id.clone());
        self.loading = Some(cx.spawn(async move |page, cx| {
            let result = cx
                .background_spawn(async move { library.playlist(&id) })
                .await;
            if page.update(cx, |page, cx| page.show(result, cx)).is_err() {
                tracing::debug!("the playlist page closed before the playlist loaded");
            }
        }));
    }

    fn show(
        &mut self,
        result: Result<PlaylistDetail, loom_subsonic::SubsonicError>,
        cx: &mut Context<Self>,
    ) {
        let detail = match result {
            Ok(detail) => detail,
            Err(error) => {
                tracing::warn!(%error, "could not load the playlist");
                if !matches!(self.state, PlaylistState::Ready(_)) {
                    self.state = PlaylistState::Failed;
                }
                cx.notify();
                return;
            }
        };
        self.state = PlaylistState::Ready(LoadedPlaylist::from(&detail));
        self.tracks
            .update(cx, |table, cx| table.set_tracks(detail.tracks, cx));
        cx.notify();
    }

    pub(super) fn title(&self) -> Option<SharedString> {
        match &self.state {
            PlaylistState::Ready(loaded) => Some(loaded.playlist.name.clone().into()),
            PlaylistState::Loading | PlaylistState::Failed => None,
        }
    }

    fn render_header(&self, loaded: &LoadedPlaylist, cx: &mut Context<Self>) -> AnyElement {
        let cover = self.render_cover_art(loaded.playlist.cover_art.as_ref(), cx);
        div()
            .flex()
            .items_end()
            .gap(px(HEADER_GAP))
            .pb(px(HEADER_BOTTOM))
            .child(cover)
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(INFO_GAP))
                    .child(
                        div()
                            .text_size(px(EYEBROW_SIZE))
                            .text_color(palette(cx).muted_text)
                            .child(EYEBROW),
                    )
                    .child(
                        div()
                            .text_size(px(TITLE_SIZE))
                            .font_weight(FontWeight::BOLD)
                            .truncate()
                            .child(loaded.playlist.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(SUMMARY_SIZE))
                            .text_color(palette(cx).muted_text)
                            .child(loaded.summary.clone()),
                    )
                    .when_some(loaded.playlist.comment.clone(), |info, comment| {
                        info.child(
                            div()
                                .text_size(px(COMMENT_SIZE))
                                .text_color(palette(cx).muted_text)
                                .child(comment),
                        )
                    })
                    .child(self.render_actions(cx)),
            )
            .into_any_element()
    }

    fn render_actions(&self, cx: &Context<Self>) -> impl IntoElement {
        let (play, shuffle) = (self.tracks.clone(), self.tracks.clone());
        let deletion = if self.confirming_delete {
            div()
                .flex()
                .gap(px(ACTIONS_GAP))
                .child(
                    Button::new(CONFIRM_DELETE_ID)
                        .danger()
                        .label(CONFIRM_DELETE_LABEL)
                        .on_click(cx.listener(|page, _, _, cx| page.delete(cx))),
                )
                .child(
                    Button::new(CANCEL_DELETE_ID)
                        .ghost()
                        .label(CANCEL_LABEL)
                        .on_click(
                            cx.listener(|page, _, _, cx| page.set_confirming_delete(false, cx)),
                        ),
                )
                .into_any_element()
        } else {
            Button::new(DELETE_ID)
                .outline()
                .icon(Icon::empty().path(IconName::Delete.path()))
                .label(DELETE_LABEL)
                .on_click(cx.listener(|page, _, _, cx| page.set_confirming_delete(true, cx)))
                .into_any_element()
        };
        div()
            .pt(px(ACTIONS_TOP))
            .flex()
            .items_center()
            .gap(px(ACTIONS_GAP))
            .child(
                Button::new(PLAY_ID)
                    .primary()
                    .icon(Icon::empty().path(IconName::Play.path()))
                    .label(PLAY_LABEL)
                    .on_click(move |_, _, cx| play.update(cx, |table, cx| table.play_from(0, cx))),
            )
            .child(
                Button::new(SHUFFLE_ID)
                    .outline()
                    .icon(Icon::empty().path(IconName::Shuffle.path()))
                    .label(SHUFFLE_LABEL)
                    .on_click(move |_, _, cx| shuffle.update(cx, |table, cx| table.shuffle(cx))),
            )
            .child(deletion)
            .children(self.render_remove_photo(cx))
    }
}

impl Render for PlaylistPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div()
            .size_full()
            .flex()
            .flex_col()
            .p(px(PAGE_PADDING))
            .pb(px(PAGE_BOTTOM_PADDING))
            .bg(palette(cx).surface);
        match &self.state {
            PlaylistState::Loading => page.child(render_status(LOADING_LABEL, cx)),
            PlaylistState::Failed => page.child(render_status(FAILED_LABEL, cx)),
            PlaylistState::Ready(loaded) => page
                .child(self.render_header(loaded, cx))
                .child(self.tracks.clone()),
        }
    }
}

fn summary(detail: &PlaylistDetail) -> String {
    let songs = detail.tracks.len();
    let noun = if songs == 1 {
        SONG_SINGULAR
    } else {
        SONG_PLURAL
    };
    let minutes = detail
        .tracks
        .iter()
        .filter_map(|track| track.duration)
        .sum::<Duration>()
        .as_secs()
        .div_ceil(SECONDS_PER_MINUTE);
    detail
        .playlist
        .owner
        .iter()
        .cloned()
        .chain([
            format!("{songs} {noun}"),
            format!("{minutes} {MINUTES_SUFFIX}"),
        ])
        .collect::<Vec<_>>()
        .join(SUMMARY_SEPARATOR)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, TestAppContext};
    use loom_audio::Command;
    use loom_domain::TrackId;

    use super::*;
    use crate::app_shell::library::{Browser, LibraryContent};
    use crate::app_shell::playlist_shelf::{PlaylistShelf, entry_id};
    use crate::app_shell::sidebar::LibraryView;
    use crate::app_shell::test_support::{
        FakeConnector, LONG_PLAYLIST, LONG_PLAYLIST_TRACKS, click, open_shell, saved_server,
    };
    use crate::app_shell::track_table::row_id;
    use crate::app_shell::{AppShell, Screen};

    const FIFTH_TRACK: usize = 4;

    struct Opened {
        window: AnyWindowHandle,
        shell: Entity<AppShell>,
        connector: Arc<FakeConnector>,
    }

    impl Opened {
        fn browser_read<T>(
            &self,
            cx: &TestAppContext,
            read: impl Fn(&Browser, &gpui_kit::App) -> Option<T>,
        ) -> Option<T> {
            cx.read(|cx| match &self.shell.read(cx).screen {
                Screen::Library {
                    content: LibraryContent::Ready(browser),
                    ..
                } => read(browser, cx),
                Screen::Library { .. } | Screen::Connect(_) => None,
            })
        }

        fn shelf(&self, cx: &TestAppContext) -> Option<Entity<PlaylistShelf>> {
            self.browser_read(cx, |browser, _| Some(browser.shelf.clone()))
        }

        fn page(&self, cx: &TestAppContext) -> Option<Entity<PlaylistPage>> {
            self.browser_read(cx, |browser, _| {
                browser.playlist.as_ref().map(|(page, _)| page.clone())
            })
        }

        fn shows(&self, cx: &mut TestAppContext, id: gpui_kit::ElementId) -> bool {
            cx.update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.try_find(id).is_some()
            })
            .unwrap_or(false)
        }
    }

    fn open_library(cx: &mut TestAppContext) -> Option<Opened> {
        let connector = Arc::new(FakeConnector::default());
        let server = saved_server().ok()?;
        let (window, shell) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
        cx.run_until_parked();
        Some(Opened {
            window,
            shell,
            connector,
        })
    }

    fn open_long_playlist(cx: &mut TestAppContext) -> Option<Opened> {
        let opened = open_library(cx)?;
        click(cx, opened.window, entry_id(LONG_PLAYLIST))?;
        Some(opened)
    }

    #[gpui::test]
    fn the_sidebar_lists_the_server_playlists(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        let names = opened
            .shelf(cx)
            .map(|shelf| cx.read(|cx| shelf.read(cx).names()));

        assert_eq!(
            names,
            Some(vec!["Playlist 0".to_owned(), "Playlist 1".to_owned()])
        );
    }

    #[gpui::test]
    fn a_long_playlist_shows_every_track_in_server_order(cx: &mut TestAppContext) {
        let opened = open_long_playlist(cx);
        assert!(opened.is_some(), "the playlist opens");
        let Some(opened) = opened else { return };

        let ids = opened.page(cx).map(|page| {
            cx.read(|cx| {
                page.read(cx)
                    .tracks
                    .read(cx)
                    .tracks()
                    .iter()
                    .map(|track| track.id.clone())
                    .collect::<Vec<_>>()
            })
        });
        let expected = (0..LONG_PLAYLIST_TRACKS)
            .map(|number| TrackId::try_from(format!("playlist-{LONG_PLAYLIST}-track-{number}")))
            .collect::<Result<Vec<_>, _>>()
            .ok();

        assert_eq!(ids, expected);
        assert!(opened.shows(cx, row_id(TRACKS_LIST_ID, 0)));
        assert!(
            !opened.shows(cx, row_id(TRACKS_LIST_ID, LONG_PLAYLIST_TRACKS - 1)),
            "only visible rows are rendered"
        );
    }

    #[gpui::test]
    fn playing_the_fifth_track_continues_with_the_sixth(cx: &mut TestAppContext) {
        let opened = open_long_playlist(cx);
        assert!(opened.is_some(), "the playlist opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, row_id(TRACKS_LIST_ID, FIFTH_TRACK)).is_some());

        let queue =
            opened
                .connector
                .player
                .commands()
                .into_iter()
                .find_map(|command| match command {
                    Command::Play(queue) => Some(queue),
                    _ => None,
                });
        let titles = queue.as_ref().map(|queue| {
            (
                queue.current().map(|track| track.title.clone()),
                queue.upcoming().next().map(|track| track.title.clone()),
            )
        });
        assert_eq!(
            titles,
            Some((Some("Song 4".to_owned()), Some("Song 5".to_owned())))
        );
    }

    #[gpui::test]
    fn the_open_playlist_is_highlighted_until_another_view_opens(cx: &mut TestAppContext) {
        let opened = open_long_playlist(cx);
        assert!(opened.is_some(), "the playlist opens");
        let Some(opened) = opened else { return };
        let selected = |cx: &TestAppContext| {
            opened
                .shelf(cx)
                .and_then(|shelf| cx.read(|cx| shelf.read(cx).selected.clone()))
        };
        assert_eq!(
            selected(cx).map(|id| id.to_string()),
            Some(format!("playlist-{LONG_PLAYLIST}"))
        );

        assert!(click(cx, opened.window, LibraryView::Albums.entry_id()).is_some());

        assert_eq!(selected(cx), None);
        assert!(opened.page(cx).is_none());
    }
}
