mod cover;
mod header;
pub(super) mod sort;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use loom_domain::{
    PlaybackState, Playlist, PlaylistDetail, PlaylistId, PlaylistSort, Track, TrackId,
};
use loom_subsonic::SubsonicError;
use rune::{Cx, DragAutoScroll, El, ScrollSpec, Tx, col};

use super::Shell;
use super::album_tile::PAGE_PADDING;
use super::chrome::PAGE_BOTTOM;
use super::library::PageId;
use super::page_scroll::PageScroll;
use super::playlists::move_entry;
use super::track_table::{RowEditing, TableEdit, TrackTable};
use crate::ActiveTheme;
use crate::background::{Change, Task};
use crate::visual::{fade_edges, status_text};

pub(super) const TRACKS_LIST_ID: &str = "playlist-track";
pub(super) const PLAY_ID: &str = "playlist-play";
pub(super) const SHUFFLE_ID: &str = "playlist-shuffle";
pub(super) const MORE_ID: &str = "playlist-more";
pub(super) const CONFIRM_DELETE_ID: &str = "playlist-confirm-delete";
pub(super) const CANCEL_DELETE_ID: &str = "playlist-cancel-delete";
pub(super) const LOAD_TASK: &str = "loom-playlist-page";

const LOADING_LABEL: &str = "Loading playlist…";
const FAILED_LABEL: &str = "Couldn't load this playlist from the server.";
const PAGE_ID: &str = "playlist-page";
const PAGE_TOP: f32 = 20.0;

pub(super) struct LoadedPlaylist {
    pub(super) playlist: Playlist,
    pub(super) summary: String,
}

impl From<&PlaylistDetail> for LoadedPlaylist {
    fn from(detail: &PlaylistDetail) -> Self {
        Self {
            playlist: detail.playlist.clone(),
            summary: header::summary(
                &detail.playlist,
                detail.tracks.len(),
                detail
                    .tracks
                    .iter()
                    .filter_map(|track| track.duration)
                    .sum(),
            ),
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

    fn songs(&self) -> Vec<Track> {
        self.tracks.in_playlist_order().cloned().collect()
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
            tracks: TrackTable::new(TRACKS_LIST_ID)
                .with_covers()
                .with_editing(editing, playlist_table_edit),
            loading: None,
        }
    }
}

fn playlist_table_edit(shell: &mut Shell, edit: TableEdit, _: &mut Tx) {
    shell.edit_open_playlist(edit);
}

pub(super) fn render(
    shell: &Shell,
    cx: &Cx<Shell>,
    page: &PlaylistPage,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let content = col()
        .key(PAGE_ID)
        .w_full()
        .px(PAGE_PADDING)
        .pt(PAGE_TOP)
        .pb(PAGE_BOTTOM);
    let content = match &page.state {
        PlaylistState::Loading => content.child(status_text(LOADING_LABEL, palette, scale)),
        PlaylistState::Failed => content.child(status_text(FAILED_LABEL, palette, scale)),
        PlaylistState::Ready(loaded) => {
            let room = shell.page_width(cx) - 2.0 * PAGE_PADDING;
            content
                .child(header::render(shell, page, loaded, room, theme, scale))
                .child(if page.tracks.is_empty() {
                    header::nothing_here(palette, scale)
                } else {
                    page.tracks.render(cx, theme)
                })
        }
    };
    page.scroll.attach(fade_edges(
        palette,
        col()
            .w_full()
            .h_full()
            .scroll(ScrollSpec::default())
            .no_scroll_anchor()
            .scroll_drag_auto_scroll(DragAutoScroll::default())
            .child(content),
    ))
}

impl Shell {
    pub(super) fn start_playlist_load(&mut self, owner: PageId, page_id: PageId) {
        let Some((playlist, library, sorts)) = self.browser_owned(owner).and_then(|browser| {
            let page = browser
                .playlist
                .as_ref()
                .filter(|page| page.id == page_id)?;
            let chosen = match page.state {
                PlaylistState::Ready(_) => None,
                PlaylistState::Loading | PlaylistState::Failed => {
                    Some(Arc::clone(&browser.playlist_sorts))
                }
            };
            Some((page.playlist.clone(), Arc::clone(&browser.library), chosen))
        }) else {
            return;
        };
        let result = self.background.run(
            LOAD_TASK,
            move || {
                let detail = library.playlist(&playlist)?;
                Ok((detail, sorts.map(|sorts| sort::saved(&*sorts, &playlist))))
            },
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
        result: Result<(PlaylistDetail, Option<PlaylistSort>), SubsonicError>,
    ) -> Change {
        if let (Some(page), Ok((detail, _))) =
            (self.open_playlist_page_mut(owner, page_id), &result)
        {
            let playlist = page.playlist.clone();
            self.remember_mosaic(owner, &playlist, &detail.tracks);
        }
        let Some(page) = self.open_playlist_page_mut(owner, page_id) else {
            return Change::Silent;
        };
        page.loading = None;
        match result {
            Ok((detail, order)) => {
                if let Some(order) = order {
                    page.tracks.show_in(order);
                }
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
                    let mut tracks = page.songs();
                    if index >= tracks.len() {
                        return None;
                    }
                    tracks.remove(index);
                    page.tracks.set_tracks(tracks);
                    Some((playlist, PageChange::Remove(index)))
                }
                TableEdit::Move { from, to } => {
                    if page.tracks.order() != PlaylistSort::PlaylistOrder {
                        return None;
                    }
                    let mut tracks = page.songs();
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
