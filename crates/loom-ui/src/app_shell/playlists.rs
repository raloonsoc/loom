use std::sync::Arc;

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::{AppContext, AsyncApp, Context, Entity, EventEmitter, Task, WeakEntity, Window};
use loom_domain::{AlbumId, Playlist, PlaylistId, TrackId};
use loom_subsonic::{PlaylistChanges, SubsonicError};

use crate::music_library::MusicLibrary;

pub(super) const ADD_TO_PLAYLIST_LABEL: &str = "Add to playlist";
const NO_PLAYLISTS_LABEL: &str = "No playlists yet";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum PlaylistEvent {
    Created(PlaylistId),
    Changed(PlaylistId),
    Deleted(PlaylistId),
    Failed(PlaylistId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TrackSource {
    Tracks(Vec<TrackId>),
    Album(AlbumId),
}

enum Edit {
    Add(TrackSource),
    Remove(usize),
    Reorder(Vec<TrackId>),
    Delete,
}

pub(super) struct Playlists {
    library: Arc<dyn MusicLibrary>,
    pub(super) entries: Vec<Playlist>,
    loading: Option<Task<()>>,
}

impl EventEmitter<PlaylistEvent> for Playlists {}

impl Playlists {
    pub(super) fn new(library: Arc<dyn MusicLibrary>, cx: &mut Context<Self>) -> Self {
        let mut playlists = Self {
            library,
            entries: Vec::new(),
            loading: None,
        };
        playlists.reload(cx);
        playlists
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        let library = Arc::clone(&self.library);
        self.loading = Some(cx.spawn(async move |playlists, cx| {
            let result = cx
                .background_spawn(async move { library.playlists() })
                .await;
            let entries = match result {
                Ok(entries) => entries,
                Err(error) => {
                    tracing::warn!(%error, "could not load the playlists");
                    return;
                }
            };
            if playlists
                .update(cx, |playlists, cx| {
                    playlists.entries = entries;
                    cx.notify();
                })
                .is_err()
            {
                tracing::debug!("the playlists closed before they loaded");
            }
        }));
    }

    pub(super) fn create(&self, name: String, cx: &mut Context<Self>) {
        let library = Arc::clone(&self.library);
        cx.spawn(async move |playlists, cx| {
            let result = cx
                .background_spawn(async move { library.create_playlist(&name, &[]) })
                .await;
            let created = match result {
                Ok(created) => created.map(|detail| detail.playlist.id),
                Err(error) => {
                    tracing::warn!(%error, "the server did not create the playlist");
                    return;
                }
            };
            if playlists
                .update(cx, |playlists, cx| {
                    playlists.reload(cx);
                    if let Some(id) = created {
                        cx.emit(PlaylistEvent::Created(id));
                    }
                })
                .is_err()
            {
                tracing::debug!("the playlists closed before the new one was created");
            }
        })
        .detach();
    }

    pub(super) fn add(&self, playlist: PlaylistId, source: TrackSource, cx: &mut Context<Self>) {
        self.apply(playlist, Edit::Add(source), cx);
    }

    pub(super) fn remove(&self, playlist: PlaylistId, index: usize, cx: &mut Context<Self>) {
        self.apply(playlist, Edit::Remove(index), cx);
    }

    pub(super) fn reorder(
        &self,
        playlist: PlaylistId,
        tracks: Vec<TrackId>,
        cx: &mut Context<Self>,
    ) {
        self.apply(playlist, Edit::Reorder(tracks), cx);
    }

    pub(super) fn delete(&self, playlist: PlaylistId, cx: &mut Context<Self>) {
        self.apply(playlist, Edit::Delete, cx);
    }

    fn apply(&self, playlist: PlaylistId, edit: Edit, cx: &mut Context<Self>) {
        let library = Arc::clone(&self.library);
        cx.spawn(async move |playlists, cx| {
            let target = playlist.clone();
            let deleting = matches!(edit, Edit::Delete);
            let result = cx
                .background_spawn(async move { send(library.as_ref(), &target, edit) })
                .await;
            let event = match (result, deleting) {
                (Ok(()), true) => PlaylistEvent::Deleted(playlist),
                (Ok(()), false) => PlaylistEvent::Changed(playlist),
                (Err(error), _) => {
                    tracing::warn!(%error, "the server did not apply the playlist edit");
                    PlaylistEvent::Failed(playlist)
                }
            };
            finish(&playlists, event, cx);
        })
        .detach();
    }
}

fn finish(playlists: &WeakEntity<Playlists>, event: PlaylistEvent, cx: &mut AsyncApp) {
    if playlists
        .update(cx, |playlists, cx| {
            playlists.reload(cx);
            cx.emit(event);
        })
        .is_err()
    {
        tracing::debug!("the playlists closed before the edit finished");
    }
}

fn send(
    library: &dyn MusicLibrary,
    playlist: &PlaylistId,
    edit: Edit,
) -> Result<(), SubsonicError> {
    match edit {
        Edit::Add(source) => {
            let added = match source {
                TrackSource::Tracks(tracks) => tracks,
                TrackSource::Album(album) => library
                    .album(&album)?
                    .tracks
                    .into_iter()
                    .map(|track| track.id)
                    .collect(),
            };
            library.update_playlist(
                playlist,
                &PlaylistChanges {
                    added,
                    ..PlaylistChanges::default()
                },
            )
        }
        Edit::Remove(index) => library.update_playlist(
            playlist,
            &PlaylistChanges {
                removed: vec![index],
                ..PlaylistChanges::default()
            },
        ),
        Edit::Reorder(tracks) => library.replace_playlist_tracks(playlist, &tracks),
        Edit::Delete => library.delete_playlist(playlist),
    }
}

pub(super) fn add_to_playlist_menu(
    menu: PopupMenu,
    playlists: &Entity<Playlists>,
    source: &TrackSource,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let (playlists, source) = (playlists.clone(), source.clone());
    menu.submenu(ADD_TO_PLAYLIST_LABEL, window, cx, move |menu, _, cx| {
        playlist_items(menu, &playlists, &source, cx)
    })
}

pub(super) fn playlist_items(
    menu: PopupMenu,
    playlists: &Entity<Playlists>,
    source: &TrackSource,
    cx: &Context<PopupMenu>,
) -> PopupMenu {
    let entries = playlists
        .read(cx)
        .entries
        .iter()
        .map(|playlist| (playlist.id.clone(), playlist.name.clone()))
        .collect::<Vec<_>>();
    if entries.is_empty() {
        return menu.item(PopupMenuItem::new(NO_PLAYLISTS_LABEL).disabled(true));
    }
    entries.into_iter().fold(menu, |menu, (id, name)| {
        let (playlists, source) = (playlists.clone(), source.clone());
        menu.item(PopupMenuItem::new(name).on_click(move |_, _, cx| {
            playlists.update(cx, |playlists, cx| {
                playlists.add(id.clone(), source.clone(), cx);
            });
        }))
    })
}

pub(super) fn move_entry<T>(entries: &mut Vec<T>, from: usize, to: usize) {
    if from >= entries.len() || to >= entries.len() || from == to {
        return;
    }
    let entry = entries.remove(from);
    entries.insert(to, entry);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, ElementId, TestAppContext};

    use super::move_entry;
    use crate::app_shell::album_grid::card_id;
    use crate::app_shell::playlist_page::{CONFIRM_DELETE_ID, DELETE_ID, TRACKS_LIST_ID};
    use crate::app_shell::playlist_shelf::{NEW_PLAYLIST_ID, NEW_PLAYLIST_NAME_ID, entry_id};
    use crate::app_shell::sidebar::LibraryView;
    use crate::app_shell::test_support::{FakeConnector, click, open_shell, saved_server};
    use crate::app_shell::track_table::row_id;

    const NEW_PLAYLIST_NAME: &str = "Road trip";
    const NEW_PLAYLIST: usize = 2;
    const MENU_ID: &str = "popup-menu";
    const SUBMENU_ID: &str = "submenu";
    const ADD_TO_PLAYLIST_ITEM: usize = 0;
    const REMOVE_ITEM: usize = 1;
    const LAST_ALBUM_TRACK: usize = 4;
    const SECOND_ROW: usize = 1;

    struct Opened {
        window: AnyWindowHandle,
        connector: Arc<FakeConnector>,
    }

    impl Opened {
        fn act(
            &self,
            cx: &mut TestAppContext,
            act: impl FnOnce(&mut gpui::Window, &mut gpui::App),
        ) {
            let acted = cx.update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                act(window, cx);
            });
            assert!(acted.is_ok(), "the window is open");
            cx.run_until_parked();
        }

        fn stored_titles(&self, name: &str) -> Option<Vec<String>> {
            self.connector
                .library
                .stored_playlists()
                .into_iter()
                .find(|detail| detail.playlist.name == name)
                .map(|detail| detail.tracks.into_iter().map(|track| track.title).collect())
        }

        fn create_playlist(&self, cx: &mut TestAppContext, name: &str) {
            assert!(click(cx, self.window, NEW_PLAYLIST_ID).is_some());
            self.act(cx, |window, cx| {
                window.click(NEW_PLAYLIST_NAME_ID, cx);
                window.input(name, cx);
                window.press("enter", cx);
            });
        }

        fn pick_from_menu(
            &self,
            cx: &mut TestAppContext,
            target: impl Into<ElementId>,
            item: usize,
        ) {
            let target = target.into();
            self.act(cx, |window, cx| window.right_click(target, cx));
            self.act(cx, |window, cx| window.within(MENU_ID).click(item, cx));
        }

        fn add_to_playlist(&self, cx: &mut TestAppContext, target: impl Into<ElementId>) {
            let target = target.into();
            self.act(cx, |window, cx| window.right_click(target, cx));
            self.act(cx, |window, cx| {
                window.within(MENU_ID).hover(ADD_TO_PLAYLIST_ITEM, cx);
            });
            self.act(cx, |window, cx| {
                window
                    .within(SUBMENU_ID)
                    .within(MENU_ID)
                    .click(NEW_PLAYLIST, cx);
            });
        }
    }

    fn open_library(cx: &mut TestAppContext) -> Option<Opened> {
        let connector = Arc::new(FakeConnector::default());
        let server = saved_server().ok()?;
        let (window, _) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
        cx.run_until_parked();
        Some(Opened { window, connector })
    }

    fn shelf_shows(cx: &mut TestAppContext, window: AnyWindowHandle, position: usize) -> bool {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(entry_id(position)).is_some()
        })
        .unwrap_or(false)
    }

    #[gpui::test]
    fn editing_a_new_playlist_keeps_the_order_shown_on_screen(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        opened.create_playlist(cx, NEW_PLAYLIST_NAME);
        assert_eq!(opened.stored_titles(NEW_PLAYLIST_NAME), Some(Vec::new()));

        assert!(click(cx, opened.window, LibraryView::Albums.entry_id()).is_some());
        opened.add_to_playlist(cx, card_id(0));
        assert!(click(cx, opened.window, entry_id(NEW_PLAYLIST)).is_some());
        opened.act(cx, |window, cx| {
            window.drag_to(
                row_id(TRACKS_LIST_ID, LAST_ALBUM_TRACK),
                row_id(TRACKS_LIST_ID, 0),
                cx,
            );
        });
        opened.pick_from_menu(cx, row_id(TRACKS_LIST_ID, SECOND_ROW), REMOVE_ITEM);

        assert_eq!(
            opened.stored_titles(NEW_PLAYLIST_NAME),
            Some(vec![
                "Track 4".to_owned(),
                "Track 1 (Feat. Guest)".to_owned(),
                "Track 2".to_owned(),
                "Track 3".to_owned(),
            ])
        );
    }

    #[gpui::test]
    fn deleting_a_playlist_removes_it_from_the_sidebar(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        opened.create_playlist(cx, NEW_PLAYLIST_NAME);
        assert!(shelf_shows(cx, opened.window, NEW_PLAYLIST));

        assert!(click(cx, opened.window, DELETE_ID).is_some());
        assert!(click(cx, opened.window, CONFIRM_DELETE_ID).is_some());

        assert_eq!(opened.stored_titles(NEW_PLAYLIST_NAME), None);
        assert!(!shelf_shows(cx, opened.window, NEW_PLAYLIST));
        assert!(shelf_shows(cx, opened.window, 1));
    }

    #[test]
    fn moving_the_last_entry_to_the_top_shifts_the_rest_down() {
        let mut entries = vec!['a', 'b', 'c', 'd'];

        move_entry(&mut entries, 3, 0);

        assert_eq!(entries, vec!['d', 'a', 'b', 'c']);
    }

    #[test]
    fn moving_an_entry_down_places_it_at_the_target_index() {
        let mut entries = vec!['a', 'b', 'c', 'd'];

        move_entry(&mut entries, 0, 2);

        assert_eq!(entries, vec!['b', 'c', 'a', 'd']);
    }

    #[test]
    fn an_out_of_range_move_changes_nothing() {
        let mut entries = vec!['a', 'b'];

        move_entry(&mut entries, 5, 0);
        move_entry(&mut entries, 0, 5);

        assert_eq!(entries, vec!['a', 'b']);
    }
}
