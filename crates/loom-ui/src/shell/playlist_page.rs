mod actions;
mod cover;

#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::Duration;

use loom_domain::{PlaybackState, Playlist, PlaylistDetail, PlaylistId, TrackId};
use loom_subsonic::SubsonicError;
use rune::{Cx, El, Tx, col};

use super::Shell;
use super::library::PageId;
use super::page_scroll::PageScroll;
use super::playlists::move_entry;
use super::track_table::{RowEditing, TableEdit, TableHeight, TrackTable};
use crate::ActiveTheme;
use crate::background::{Change, Task};
use crate::visual::status_text;

pub(super) const TRACKS_LIST_ID: &str = "playlist-track";
pub(super) const PLAY_ID: &str = "playlist-play";
pub(super) const SHUFFLE_ID: &str = "playlist-shuffle";
pub(super) const DELETE_ID: &str = "playlist-delete";
pub(super) const CONFIRM_DELETE_ID: &str = "playlist-confirm-delete";
pub(super) const CANCEL_DELETE_ID: &str = "playlist-cancel-delete";
pub(super) const LOAD_TASK: &str = "loom-playlist-page";

const LOADING_LABEL: &str = "Loading playlist…";
const FAILED_LABEL: &str = "Couldn't load this playlist from the server.";
const SUMMARY_SEPARATOR: &str = " · ";
const SONG_SINGULAR: &str = "song";
const SONG_PLURAL: &str = "songs";
const MINUTES_SUFFIX: &str = "min";
const SECONDS_PER_MINUTE: u64 = 60;
const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 96.0;

pub(super) struct LoadedPlaylist {
    pub(super) playlist: Playlist,
    pub(super) summary: String,
}

impl From<&PlaylistDetail> for LoadedPlaylist {
    fn from(detail: &PlaylistDetail) -> Self {
        Self {
            playlist: detail.playlist.clone(),
            summary: summary(detail),
        }
    }
}

pub(super) enum PlaylistState {
    Loading,
    Ready(LoadedPlaylist),
    Failed,
}

pub struct PlaylistPage {
    pub id: PageId,
    pub playlist: PlaylistId,
    pub title: Option<String>,
    pub scroll: PageScroll,
    pub(super) state: PlaylistState,
    pub(super) confirming_delete: bool,
    pub(super) tracks: TrackTable,
    loading: Option<Task>,
}

impl PlaylistPage {
    pub fn set_now_playing(&mut self, now_playing: Option<(TrackId, PlaybackState)>) {
        self.tracks.set_now_playing(now_playing);
    }

    pub(super) fn new(id: PageId, playlist: PlaylistId, scroll: PageScroll) -> Self {
        let editing = RowEditing::Playlist(playlist.clone());
        Self {
            id,
            playlist,
            title: None,
            scroll,
            state: PlaylistState::Loading,
            confirming_delete: false,
            tracks: TrackTable::new(TRACKS_LIST_ID, TableHeight::Fill)
                .with_covers()
                .with_editing(editing, playlist_table_edit),
            loading: None,
        }
    }
}

fn playlist_table_edit(shell: &mut Shell, edit: TableEdit, _: &mut Tx) {
    shell.edit_open_playlist(edit);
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

pub(super) fn render(
    shell: &Shell,
    cx: &Cx<Shell>,
    page: &PlaylistPage,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let page_el = col()
        .w_full()
        .h_full()
        .padding(PAGE_PADDING)
        .pb(PAGE_BOTTOM_PADDING)
        .fill(theme.palette.page_surface.into());
    match &page.state {
        PlaylistState::Loading => page_el.child(status_text(LOADING_LABEL, &theme.palette, scale)),
        PlaylistState::Failed => page_el.child(status_text(FAILED_LABEL, &theme.palette, scale)),
        PlaylistState::Ready(loaded) => page_el
            .child(actions::header(shell, page, loaded, theme, scale))
            .child(
                page.tracks
                    .render_with_scroll(cx, theme, Some(&page.scroll)),
            ),
    }
}

impl Shell {
    pub(super) fn start_playlist_load(&mut self, owner: PageId, page_id: PageId) {
        let Some((playlist, library)) = self.browser_owned(owner).and_then(|browser| {
            let page = browser
                .playlist
                .as_ref()
                .filter(|page| page.id == page_id)?;
            Some((page.playlist.clone(), Arc::clone(&browser.library)))
        }) else {
            return;
        };
        let result = self.background.run(
            LOAD_TASK,
            move || library.playlist(&playlist),
            move |shell, result, _| shell.finish_playlist_load(owner, page_id, result),
        );
        match result {
            Ok(task) => {
                if let Some(page) = self.open_playlist_page_mut(owner, page_id) {
                    page.loading = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not load the playlist");
                if let Some(page) = self.open_playlist_page_mut(owner, page_id) {
                    page.loading = None;
                    if !matches!(page.state, PlaylistState::Ready(_)) {
                        page.state = PlaylistState::Failed;
                    }
                }
            }
        }
    }

    fn finish_playlist_load(
        &mut self,
        owner: PageId,
        page_id: PageId,
        result: Result<PlaylistDetail, SubsonicError>,
    ) -> Change {
        let Some(page) = self.open_playlist_page_mut(owner, page_id) else {
            return Change::Silent;
        };
        page.loading = None;
        match result {
            Ok(detail) => {
                page.title = Some(detail.playlist.name.clone());
                page.state = PlaylistState::Ready(LoadedPlaylist::from(&detail));
                page.tracks.set_tracks(detail.tracks);
            }
            Err(error) => {
                tracing::warn!(%error, "could not load the playlist");
                if !matches!(page.state, PlaylistState::Ready(_)) {
                    page.state = PlaylistState::Failed;
                }
            }
        }
        Change::Visible
    }

    pub(super) fn reload_playlist_if_open(&mut self, playlist: &PlaylistId) {
        let open = self.browser().and_then(|browser| {
            let page = browser.playlist.as_ref()?;
            (page.playlist == *playlist).then_some((browser.id, page.id))
        });
        if let Some((owner, page_id)) = open {
            self.start_playlist_load(owner, page_id);
        }
    }

    fn open_playlist_page_mut(
        &mut self,
        owner: PageId,
        page_id: PageId,
    ) -> Option<&mut PlaylistPage> {
        self.browser_owned_mut(owner)?
            .playlist
            .as_mut()
            .filter(|page| page.id == page_id)
    }

    pub(super) fn edit_open_playlist(&mut self, edit: TableEdit) {
        let Some(owner) = self.browser().map(|browser| browser.id) else {
            return;
        };
        let Some((playlist, change)) = self.browser_owned_mut(owner).and_then(|browser| {
            let page = browser.playlist.as_mut()?;
            let playlist = page.playlist.clone();
            match edit {
                TableEdit::Remove(index) => {
                    let mut tracks = page.tracks.tracks().to_vec();
                    if index >= tracks.len() {
                        return None;
                    }
                    tracks.remove(index);
                    page.tracks.set_tracks(tracks);
                    Some((playlist, PageChange::Remove(index)))
                }
                TableEdit::Move { from, to } => {
                    let mut tracks = page.tracks.tracks().to_vec();
                    move_entry(&mut tracks, from, to);
                    let order = tracks.iter().map(|track| track.id.clone()).collect();
                    page.tracks.set_tracks(tracks);
                    Some((playlist, PageChange::Reorder(order)))
                }
            }
        }) else {
            return;
        };
        match change {
            PageChange::Remove(index) => self.remove_from_playlist(playlist, index),
            PageChange::Reorder(order) => self.reorder_playlist(playlist, order),
        }
    }

    pub(super) fn play_open_playlist(&mut self) {
        let Some(tracks) = self
            .browser()
            .and_then(|browser| browser.playlist.as_ref())
            .map(|page| page.tracks.tracks().to_vec())
        else {
            return;
        };
        self.play_tracks(tracks, 0);
    }

    pub(super) fn shuffle_open_playlist(&mut self) {
        let Some(tracks) = self
            .browser()
            .and_then(|browser| browser.playlist.as_ref())
            .map(|page| page.tracks.tracks().to_vec())
        else {
            return;
        };
        self.shuffle_tracks(tracks);
    }

    pub(super) fn set_confirming_delete(&mut self, confirming: bool) {
        let Some(page) = self.open_playlist_page_mut_any() else {
            return;
        };
        page.confirming_delete = confirming;
    }

    pub(super) fn confirm_delete_open_playlist(&mut self) {
        let Some(playlist) = self.browser_mut().and_then(|browser| {
            let page = browser.playlist.as_mut()?;
            page.confirming_delete = false;
            Some(page.playlist.clone())
        }) else {
            return;
        };
        self.delete_playlist(playlist);
    }

    fn open_playlist_page_mut_any(&mut self) -> Option<&mut PlaylistPage> {
        self.browser_mut()?.playlist.as_mut()
    }
}

enum PageChange {
    Remove(usize),
    Reorder(Vec<TrackId>),
}
