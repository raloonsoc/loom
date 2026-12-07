mod commands;
mod view;

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Pixels, Point, Subscription, Task,
    Window,
};
use loom_domain::{Album, AlbumId, ArtistId, CoverArtId, Favorite, PlaylistId, ShareTarget, Track};
use loom_subsonic::StarTarget;

use super::annotation_sync::{AnnotationSync, FavoriteChanged};
use super::cover_cache::CoverCache;
use super::instant_mix::{InstantMix, MixSeed};
use super::player_bar::PlayerBar;
use super::playlists::{Playlists, TrackSource};
use crate::music_library::MusicLibrary;
pub(super) use commands::MenuCommand;
#[cfg(test)]
pub(super) use view::{ACTION_MENU_ID, BACK_ROW_ID, command_row_id, playlist_row_id};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PlaylistEntry {
    pub(super) playlist: PlaylistId,
    pub(super) index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MenuTarget {
    Track {
        track: Box<Track>,
        entry: Option<PlaylistEntry>,
    },
    Album(Box<Album>),
}

impl MenuTarget {
    fn star_target(&self) -> StarTarget {
        match self {
            Self::Track { track, .. } => StarTarget::Track(track.id.clone()),
            Self::Album(album) => StarTarget::Album(album.id.clone()),
        }
    }

    fn favorite(&self) -> Favorite {
        match self {
            Self::Track { track, .. } => track.favorite,
            Self::Album(album) => album.favorite,
        }
    }

    fn source(&self) -> TrackSource {
        match self {
            Self::Track { track, .. } => TrackSource::Tracks(vec![track.id.clone()]),
            Self::Album(album) => TrackSource::Album(album.id.clone()),
        }
    }

    fn share_target(&self) -> ShareTarget {
        match self {
            Self::Track { track, .. } => ShareTarget::Track(track.id.clone()),
            Self::Album(album) => ShareTarget::Album(album.id.clone()),
        }
    }

    fn album(&self) -> Option<&AlbumId> {
        match self {
            Self::Track { track, .. } => track.album_id.as_ref(),
            Self::Album(_) => None,
        }
    }

    fn artist(&self) -> Option<&ArtistId> {
        match self {
            Self::Track { track, .. } => track.artists.primary_id(),
            Self::Album(album) => album.artists.primary_id(),
        }
    }

    fn entry(&self) -> Option<&PlaylistEntry> {
        match self {
            Self::Track { entry, .. } => entry.as_ref(),
            Self::Album(_) => None,
        }
    }

    fn cover_art(&self) -> Option<&CoverArtId> {
        match self {
            Self::Track { track, .. } => track.cover_art.as_ref(),
            Self::Album(album) => album.cover_art.as_ref(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MenuRequest {
    OpenAlbum(AlbumId),
    OpenArtist(ArtistId),
    Remove(PlaylistEntry),
    Share(ShareTarget),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuPage {
    Actions,
    Playlists,
}

struct OpenMenu {
    target: MenuTarget,
    position: Point<Pixels>,
    page: MenuPage,
    highlighted: Option<usize>,
}

pub(super) struct ActionMenu {
    library: Arc<dyn MusicLibrary>,
    playlists: Entity<Playlists>,
    favorites: Entity<AnnotationSync>,
    player: Option<Entity<PlayerBar>>,
    covers: Entity<CoverCache>,
    mix: Entity<InstantMix>,
    focus_handle: FocusHandle,
    open: Option<OpenMenu>,
    known_favorites: HashMap<StarTarget, Favorite>,
    fetching: Option<Task<()>>,
    pub(super) sharing: bool,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<MenuRequest> for ActionMenu {}

pub(super) struct MenuServices {
    pub(super) library: Arc<dyn MusicLibrary>,
    pub(super) playlists: Entity<Playlists>,
    pub(super) favorites: Entity<AnnotationSync>,
    pub(super) player: Option<Entity<PlayerBar>>,
    pub(super) covers: Entity<CoverCache>,
    pub(super) mix: Entity<InstantMix>,
}

impl ActionMenu {
    pub(super) fn new(services: MenuServices, cx: &mut Context<Self>) -> Self {
        let MenuServices {
            library,
            playlists,
            favorites,
            player,
            covers,
            mix,
        } = services;
        let subscriptions = [
            cx.observe(&covers, |_, _, cx| cx.notify()),
            cx.observe(&playlists, |_, _, cx| cx.notify()),
            cx.subscribe(&favorites, |menu, _, change: &FavoriteChanged, cx| {
                menu.known_favorites
                    .insert(change.target.clone(), change.favorite);
                cx.notify();
            }),
        ];
        Self {
            library,
            playlists,
            favorites,
            player,
            covers,
            mix,
            focus_handle: cx.focus_handle(),
            open: None,
            known_favorites: HashMap::new(),
            fetching: None,
            sharing: false,
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn open(
        &mut self,
        target: MenuTarget,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open = Some(OpenMenu {
            target,
            position,
            page: MenuPage::Actions,
            highlighted: None,
        });
        cx.defer_in(window, |menu, window, cx| {
            window.focus(&menu.focus_handle, cx);
        });
        cx.notify();
    }

    pub(super) fn close(&mut self, cx: &mut Context<Self>) {
        if self.open.take().is_some() {
            cx.notify();
        }
    }

    #[cfg(test)]
    pub(super) fn target(&self) -> Option<&MenuTarget> {
        self.open.as_ref().map(|open| &open.target)
    }

    fn favorite_of(&self, target: &MenuTarget) -> Favorite {
        self.known_favorites
            .get(&target.star_target())
            .copied()
            .unwrap_or_else(|| target.favorite())
    }

    fn commands(&self) -> Vec<MenuCommand> {
        self.open.as_ref().map_or_else(Vec::new, |open| {
            MenuCommand::available(&open.target, self.sharing)
        })
    }

    fn playlist_ids(&self, cx: &App) -> Vec<PlaylistId> {
        self.playlists
            .read(cx)
            .entries
            .iter()
            .map(|playlist| playlist.id.clone())
            .collect()
    }

    fn row_count(&self, cx: &App) -> usize {
        match self.open.as_ref().map(|open| open.page) {
            Some(MenuPage::Actions) => self.commands().len(),
            Some(MenuPage::Playlists) => self.playlist_ids(cx).len(),
            None => 0,
        }
    }

    fn move_highlight(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.row_count(cx);
        let Some(open) = self.open.as_mut() else {
            return;
        };
        if count == 0 {
            return;
        }
        let next = match open.highlighted {
            Some(current) => current.saturating_add_signed(step).min(count - 1),
            None if step < 0 => count - 1,
            None => 0,
        };
        open.highlighted = Some(next);
        cx.notify();
    }

    fn highlight(&mut self, position: usize, cx: &mut Context<Self>) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        if open.highlighted != Some(position) {
            open.highlighted = Some(position);
            cx.notify();
        }
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open.as_ref() else {
            return;
        };
        let Some(highlighted) = open.highlighted else {
            return;
        };
        match open.page {
            MenuPage::Actions => {
                if let Some(command) = self.commands().get(highlighted).copied() {
                    self.run(command, window, cx);
                }
            }
            MenuPage::Playlists => {
                if let Some(playlist) = self.playlist_ids(cx).get(highlighted).cloned() {
                    self.add_to_playlist(playlist, cx);
                }
            }
        }
    }

    fn back(&mut self, cx: &mut Context<Self>) {
        match self.open.as_mut() {
            Some(open) if open.page == MenuPage::Playlists => {
                open.page = MenuPage::Actions;
                open.highlighted = None;
                cx.notify();
            }
            Some(_) | None => self.close(cx),
        }
    }

    fn run(&mut self, command: MenuCommand, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.open.as_ref().map(|open| open.target.clone()) else {
            return;
        };
        if !MenuCommand::available(&target, self.sharing).contains(&command) {
            return;
        }
        match command {
            MenuCommand::Play => self.with_tracks(&target, cx, |player, tracks| {
                player.play(tracks, 0);
            }),
            MenuCommand::PlayNext => {
                self.with_tracks(&target, cx, PlayerBar::play_next);
            }
            MenuCommand::AddToQueue => {
                self.with_tracks(&target, cx, PlayerBar::add_to_queue);
            }
            MenuCommand::AddToPlaylist => {
                if let Some(open) = self.open.as_mut() {
                    open.page = MenuPage::Playlists;
                    open.highlighted = None;
                }
                window.focus(&self.focus_handle, cx);
                cx.notify();
                return;
            }
            MenuCommand::Favorite => {
                let favorite = !self.favorite_of(&target);
                self.favorites.update(cx, |sync, cx| {
                    sync.set(target.star_target(), favorite, cx);
                });
            }
            MenuCommand::GoToAlbum => {
                if let Some(album) = target.album() {
                    cx.emit(MenuRequest::OpenAlbum(album.clone()));
                }
            }
            MenuCommand::GoToArtist => {
                if let Some(artist) = target.artist() {
                    cx.emit(MenuRequest::OpenArtist(artist.clone()));
                }
            }
            MenuCommand::StartMix => {
                if let MenuTarget::Track { track, .. } = target {
                    self.mix
                        .update(cx, |mix, cx| mix.start(MixSeed::Track(track), cx));
                }
            }
            MenuCommand::Share => cx.emit(MenuRequest::Share(target.share_target())),
            MenuCommand::RemoveFromPlaylist => {
                if let Some(entry) = target.entry() {
                    cx.emit(MenuRequest::Remove(entry.clone()));
                }
            }
        }
        self.close(cx);
    }

    fn add_to_playlist(&mut self, playlist: PlaylistId, cx: &mut Context<Self>) {
        let Some(source) = self.open.as_ref().map(|open| open.target.source()) else {
            return;
        };
        self.playlists
            .update(cx, |playlists, cx| playlists.add(playlist, source, cx));
        self.close(cx);
    }

    pub(super) fn with_tracks(
        &mut self,
        target: &MenuTarget,
        cx: &mut Context<Self>,
        apply: impl FnOnce(&mut PlayerBar, Vec<Track>) + 'static,
    ) {
        let Some(player) = self.player.clone() else {
            return;
        };
        match target {
            MenuTarget::Track { track, .. } => {
                let tracks = vec![track.as_ref().clone()];
                player.update(cx, |player, _| apply(player, tracks));
            }
            MenuTarget::Album(album) => {
                let (library, id) = (Arc::clone(&self.library), album.id.clone());
                let player = player.downgrade();
                self.fetching = Some(cx.spawn(async move |_, cx| {
                    let result = cx.background_spawn(async move { library.album(&id) }).await;
                    let tracks = match result {
                        Ok(detail) => detail.tracks,
                        Err(error) => {
                            tracing::warn!(%error, "could not load the album's tracks");
                            return;
                        }
                    };
                    if player
                        .update(cx, |player, _| apply(player, tracks))
                        .is_err()
                    {
                        tracing::debug!("the player closed before the album loaded");
                    }
                }));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, ElementId, Entity, Pixels, TestAppContext};
    use loom_audio::Command;
    use loom_domain::{AlbumId, PlaylistId, QueuePlacement, Track, TrackId};

    use super::{
        ACTION_MENU_ID, ActionMenu, BACK_ROW_ID, MenuTarget, PlaylistEntry, command_row_id,
        playlist_row_id,
    };
    use crate::app_shell::Screen;
    use crate::app_shell::album_detail::{ALBUM_MORE_ID, track_id};
    use crate::app_shell::album_grid::card_id;
    use crate::app_shell::entrance::ENTRANCE;
    use crate::app_shell::library::LibraryContent;
    use crate::app_shell::player_bar::tests::{last_command, start_first_track};
    use crate::app_shell::playlist_page::TRACKS_LIST_ID;
    use crate::app_shell::playlist_shelf::entry_id;
    use crate::app_shell::sidebar::LibraryView;
    use crate::app_shell::test_support::{
        FakeLibrary, OpenedAlbum, TRACKS_PER_ALBUM, click, open_first_album,
    };
    use crate::app_shell::track_table::{MORE_BUTTON_ID, row_id};

    const FIRST_ALBUM: &str = "album-0";
    const SECOND_ALBUM: usize = 1;
    const THIRD_TRACK: usize = 2;
    const LAST_TRACK: usize = TRACKS_PER_ALBUM - 1;
    const PLAY_NEXT_ROW: usize = 1;
    const ADD_TO_QUEUE_ROW: usize = 2;
    const ADD_TO_PLAYLIST_ROW: usize = 3;
    const SHORT_PLAYLIST: usize = 1;
    const SHORT_PLAYLIST_ID: &str = "playlist-1";
    const SECOND_ENTRY: usize = 1;

    fn act(
        opened: &OpenedAlbum,
        cx: &mut TestAppContext,
        act: impl FnOnce(&mut gpui::Window, &mut gpui::App),
    ) {
        let acted = cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            act(window, cx);
        });
        assert!(acted.is_ok(), "the window is open");
        cx.run_until_parked();
    }

    fn right_click(opened: &OpenedAlbum, cx: &mut TestAppContext, id: impl Into<ElementId>) {
        let id = id.into();
        act(opened, cx, |window, cx| window.right_click(id, cx));
    }

    fn press(opened: &OpenedAlbum, cx: &mut TestAppContext, keys: &str) {
        act(opened, cx, |window, cx| window.press(keys, cx));
    }

    fn menu(opened: &OpenedAlbum, cx: &TestAppContext) -> Option<Entity<ActionMenu>> {
        cx.read(|cx| opened.shell.read(cx).action_menu())
    }

    fn target(opened: &OpenedAlbum, cx: &TestAppContext) -> Option<MenuTarget> {
        let menu = menu(opened, cx)?;
        cx.read(|cx| menu.read(cx).target().cloned())
    }

    fn shows(opened: &OpenedAlbum, cx: &mut TestAppContext, id: impl Into<ElementId>) -> bool {
        let id = id.into();
        cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(id).is_some()
        })
        .unwrap_or(false)
    }

    fn album_tracks(album: &str) -> Vec<Track> {
        AlbumId::try_from(album)
            .ok()
            .and_then(|album| FakeLibrary::tracks(&album).ok())
            .unwrap_or_default()
    }

    fn album_track(position: usize) -> Option<Track> {
        album_tracks(FIRST_ALBUM).get(position).cloned()
    }

    fn inserted(opened: &OpenedAlbum) -> Option<(Vec<TrackId>, QueuePlacement)> {
        match last_command(opened)? {
            Command::Insert { tracks, placement } => Some((
                tracks.into_iter().map(|track| track.id).collect(),
                placement,
            )),
            _ => None,
        }
    }

    fn ids(tracks: Vec<Track>) -> Vec<TrackId> {
        tracks.into_iter().map(|track| track.id).collect()
    }

    fn stored_ids(opened: &OpenedAlbum, playlist: &str) -> Option<Vec<TrackId>> {
        let playlist = PlaylistId::try_from(playlist).ok()?;
        opened
            .connector
            .library
            .stored_playlists()
            .into_iter()
            .find(|detail| detail.playlist.id == playlist)
            .map(|detail| ids(detail.tracks))
    }

    fn opens_artist_page(opened: &OpenedAlbum, cx: &TestAppContext) -> bool {
        cx.read(|cx| match &opened.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser.artist.is_some(),
            Screen::Library { .. } | Screen::Connect(_) => false,
        })
    }

    fn menu_top(opened: &OpenedAlbum, cx: &mut TestAppContext) -> Option<Pixels> {
        cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window
                .try_find(ACTION_MENU_ID)
                .map(|menu| menu.bounds().top())
        })
        .ok()
        .flatten()
    }

    #[gpui::test]
    fn the_menu_eases_into_place_when_it_opens(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        right_click(&opened, cx, track_id(THIRD_TRACK));
        let entering = menu_top(&opened, cx);
        cx.executor().advance_clock(ENTRANCE);
        let settled = menu_top(&opened, cx);

        assert!(settled.is_some());
        assert!(entering > settled, "{entering:?} starts below {settled:?}");
    }

    #[gpui::test]
    fn right_clicking_a_song_opens_the_menu_for_that_song(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        right_click(&opened, cx, track_id(THIRD_TRACK));

        assert!(shows(&opened, cx, ACTION_MENU_ID));
        assert_eq!(
            target(&opened, cx),
            album_track(THIRD_TRACK).map(|track| MenuTarget::Track {
                track: Box::new(track),
                entry: None,
            })
        );
    }

    #[gpui::test]
    fn play_next_puts_the_song_after_the_playing_track_and_closes(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "a track plays");
        let Some((opened, _)) = started else { return };

        right_click(&opened, cx, track_id(THIRD_TRACK));
        assert!(click(cx, opened.window, command_row_id(PLAY_NEXT_ROW)).is_some());

        assert_eq!(
            inserted(&opened),
            Some((
                ids(album_track(THIRD_TRACK).into_iter().collect()),
                QueuePlacement::Next
            ))
        );
        assert!(!shows(&opened, cx, ACTION_MENU_ID));
    }

    #[gpui::test]
    fn the_queue_key_adds_the_song_to_the_end_of_the_queue(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "a track plays");
        let Some((opened, _)) = started else { return };

        right_click(&opened, cx, track_id(LAST_TRACK));
        press(&opened, cx, "q");

        assert_eq!(
            inserted(&opened),
            Some((
                ids(album_track(LAST_TRACK).into_iter().collect()),
                QueuePlacement::Last
            ))
        );
    }

    #[gpui::test]
    fn arrow_keys_and_enter_run_the_highlighted_action(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "a track plays");
        let Some((opened, _)) = started else { return };

        right_click(&opened, cx, track_id(THIRD_TRACK));
        for key in ["down", "down", "down", "enter"] {
            press(&opened, cx, key);
        }

        assert_eq!(
            inserted(&opened),
            Some((
                ids(album_track(THIRD_TRACK).into_iter().collect()),
                QueuePlacement::Last
            ))
        );
    }

    #[gpui::test]
    fn queueing_an_album_card_queues_every_track_in_order(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "a track plays");
        let Some((opened, _)) = started else { return };
        assert!(click(cx, opened.window, LibraryView::Albums.entry_id()).is_some());

        right_click(&opened, cx, card_id(SECOND_ALBUM));
        assert!(click(cx, opened.window, command_row_id(ADD_TO_QUEUE_ROW)).is_some());

        assert_eq!(
            inserted(&opened),
            Some((
                ids(album_tracks(&format!("album-{SECOND_ALBUM}"))),
                QueuePlacement::Last
            ))
        );
    }

    #[gpui::test]
    fn adding_a_song_to_a_playlist_stores_it_on_the_server(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        right_click(&opened, cx, track_id(THIRD_TRACK));
        assert!(click(cx, opened.window, command_row_id(ADD_TO_PLAYLIST_ROW)).is_some());
        assert!(click(cx, opened.window, playlist_row_id(SHORT_PLAYLIST)).is_some());

        let last = stored_ids(&opened, SHORT_PLAYLIST_ID).and_then(|ids| ids.last().cloned());
        assert_eq!(last, album_track(THIRD_TRACK).map(|track| track.id));
        assert!(!shows(&opened, cx, ACTION_MENU_ID));
    }

    #[gpui::test]
    fn escape_leaves_the_playlist_page_before_closing(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        right_click(&opened, cx, track_id(THIRD_TRACK));
        assert!(click(cx, opened.window, command_row_id(ADD_TO_PLAYLIST_ROW)).is_some());
        assert!(shows(&opened, cx, BACK_ROW_ID));

        press(&opened, cx, "escape");
        assert!(shows(&opened, cx, ACTION_MENU_ID));
        assert!(!shows(&opened, cx, BACK_ROW_ID));

        press(&opened, cx, "escape");
        assert!(!shows(&opened, cx, ACTION_MENU_ID));
    }

    #[gpui::test]
    fn the_more_button_on_a_playlist_row_removes_that_entry(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };
        assert!(click(cx, opened.window, entry_id(SHORT_PLAYLIST)).is_some());
        let removed =
            stored_ids(&opened, SHORT_PLAYLIST_ID).and_then(|ids| ids.get(SECOND_ENTRY).cloned());

        act(&opened, cx, |window, cx| {
            window.hover(row_id(TRACKS_LIST_ID, SECOND_ENTRY), cx);
        });
        act(&opened, cx, |window, cx| {
            window
                .within(row_id(TRACKS_LIST_ID, SECOND_ENTRY))
                .click(MORE_BUTTON_ID, cx);
        });
        let entry = PlaylistId::try_from(SHORT_PLAYLIST_ID)
            .ok()
            .map(|playlist| PlaylistEntry {
                playlist,
                index: SECOND_ENTRY,
            });
        assert!(matches!(
            target(&opened, cx),
            Some(MenuTarget::Track { entry: shown, .. }) if shown == entry
        ));
        press(&opened, cx, "backspace");

        let stored = stored_ids(&opened, SHORT_PLAYLIST_ID).unwrap_or_default();
        assert!(removed.is_some_and(|removed| !stored.contains(&removed)));
    }

    #[gpui::test]
    fn the_album_header_menu_goes_to_the_artist(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, ALBUM_MORE_ID).is_some());
        assert!(matches!(target(&opened, cx), Some(MenuTarget::Album(_))));
        press(&opened, cx, "r");

        assert!(opens_artist_page(&opened, cx));
        assert!(!shows(&opened, cx, ACTION_MENU_ID));
    }

    #[gpui::test]
    fn a_shared_menu_follows_the_last_song_clicked(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        right_click(&opened, cx, track_id(THIRD_TRACK));
        right_click(&opened, cx, track_id(0));

        assert_eq!(
            target(&opened, cx),
            album_track(0).map(|track| MenuTarget::Track {
                track: Box::new(track),
                entry: None,
            })
        );
    }
}
