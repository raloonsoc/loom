use std::collections::HashMap;
use std::sync::Arc;

use loom_domain::{AlbumId, CoverArtId, Playlist, PlaylistId, PlaylistSort, TrackId};
use loom_subsonic::{PlaylistChanges, SubsonicError};
use rune::Tx;

use super::Shell;
use super::library::PageId;
use super::playlist_mosaic::Mosaic;
use super::sidebar::LibraryView;
use crate::MusicLibrary;
use crate::background::{Change, Task};

pub(super) const RELOAD_TASK: &str = "loom-playlists";
pub(super) const CREATE_TASK: &str = "loom-playlist-create";
pub(super) const EDIT_TASK: &str = "loom-playlist-edit";

pub(super) struct Playlists {
    pub(super) entries: Vec<Playlist>,
    pub(super) mosaics: HashMap<PlaylistId, Mosaic>,
    pub(super) reading: Option<Task>,
    loading: Option<Task>,
}

impl Playlists {
    pub(super) fn new() -> Self {
        Self {
            entries: Vec::new(),
            mosaics: HashMap::new(),
            reading: None,
            loading: None,
        }
    }

    pub(super) fn restore(&mut self, playlists: Vec<Playlist>) {
        self.entries = playlists;
    }

    pub(super) fn remember_mosaic(&mut self, playlist: PlaylistId, mosaic: Mosaic) -> Change {
        if self.mosaics.get(&playlist) == Some(&mosaic) {
            return Change::Silent;
        }
        self.mosaics.insert(playlist, mosaic);
        Change::Visible
    }

    pub(super) fn covers_of<'a>(&'a self, playlist: &'a Playlist) -> &'a [CoverArtId] {
        match (&playlist.cover_art, self.mosaics.get(&playlist.id)) {
            (Some(cover), _) => std::slice::from_ref(cover),
            (None, Some(mosaic)) => mosaic.covers(),
            (None, None) => &[],
        }
    }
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

impl Shell {
    pub(super) fn reload_playlists(&mut self) {
        let Some((owner, library)) = self
            .browser()
            .map(|browser| (browser.id, Arc::clone(&browser.library)))
        else {
            return;
        };
        let Some(kept) = self.browser().map(|browser| browser.kept.clone()) else {
            return;
        };
        let result = self.background.run(
            RELOAD_TASK,
            move || {
                library
                    .playlists()
                    .inspect(|playlists| kept.keep_playlists(playlists))
            },
            move |shell, result, _| shell.finish_playlists_load(owner, result),
        );
        match result {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.playlists.loading = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not load the playlists");
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.playlists.loading = None;
                }
            }
        }
    }

    fn finish_playlists_load(
        &mut self,
        owner: PageId,
        result: Result<Vec<Playlist>, SubsonicError>,
    ) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        browser.playlists.loading = None;
        match result {
            Ok(entries) => {
                browser.playlists.mosaics.retain(|id, mosaic| {
                    !mosaic.is_empty() && entries.iter().any(|playlist| playlist.id == *id)
                });
                browser
                    .known
                    .retain_playlists(|id| entries.iter().any(|playlist| playlist.id == *id));
                browser.playlists.entries = entries;
                self.load_next_mosaic(owner);
                Change::Visible
            }
            Err(error) => {
                tracing::warn!(%error, "could not load the playlists");
                Change::Silent
            }
        }
    }

    pub(super) fn create_playlist(&mut self, name: String) {
        let Some((owner, library)) = self
            .browser()
            .map(|browser| (browser.id, Arc::clone(&browser.library)))
        else {
            return;
        };
        let result = self.background.run(
            CREATE_TASK,
            move || library.create_playlist(&name, &[]),
            move |shell, result, tx| shell.finish_create_playlist(owner, result, tx),
        );
        match result {
            Ok(task) => task.detach(),
            Err(error) => tracing::warn!(%error, "could not create the playlist"),
        }
    }

    fn finish_create_playlist(
        &mut self,
        owner: PageId,
        result: Result<Option<loom_domain::PlaylistDetail>, SubsonicError>,
        tx: &mut Tx,
    ) -> Change {
        if self.browser_owned(owner).is_none() {
            return Change::Silent;
        }
        let created = match result {
            Ok(created) => created.map(|detail| detail.playlist.id),
            Err(error) => {
                tracing::warn!(%error, "the server did not create the playlist");
                return Change::Silent;
            }
        };
        self.reload_playlists();
        if let Some(id) = created {
            self.open_playlist(id, tx);
        }
        Change::Visible
    }

    pub(super) fn add_to_playlist(&mut self, playlist: PlaylistId, source: TrackSource) {
        self.send_playlist_edit(playlist, Edit::Add(source));
    }

    pub(super) fn remove_from_playlist(&mut self, playlist: PlaylistId, index: usize) {
        self.send_playlist_edit(playlist, Edit::Remove(index));
    }

    pub(super) fn reorder_playlist(&mut self, playlist: PlaylistId, tracks: Vec<TrackId>) {
        self.send_playlist_edit(playlist, Edit::Reorder(tracks));
    }

    pub(super) fn delete_playlist(&mut self, playlist: PlaylistId) {
        self.send_playlist_edit(playlist, Edit::Delete);
    }

    fn send_playlist_edit(&mut self, playlist: PlaylistId, edit: Edit) {
        let Some((owner, library)) = self
            .browser()
            .map(|browser| (browser.id, Arc::clone(&browser.library)))
        else {
            return;
        };
        let target = playlist.clone();
        let deleting = matches!(edit, Edit::Delete);
        let result = self.background.run(
            EDIT_TASK,
            move || send(library.as_ref(), &target, edit),
            move |shell, result, tx| {
                shell.finish_playlist_edit(owner, &playlist, deleting, result, tx)
            },
        );
        match result {
            Ok(task) => task.detach(),
            Err(error) => tracing::warn!(%error, "could not schedule the playlist edit"),
        }
    }

    fn finish_playlist_edit(
        &mut self,
        owner: PageId,
        playlist: &PlaylistId,
        deleting: bool,
        result: Result<(), SubsonicError>,
        tx: &mut Tx,
    ) -> Change {
        if self.browser_owned(owner).is_none() {
            return Change::Silent;
        }
        self.reload_playlists();
        match (result, deleting) {
            (Ok(()), true) => self.handle_playlist_deleted(playlist, tx),
            (Ok(()), false) => self.reload_playlist_if_open(playlist),
            (Err(error), _) => {
                tracing::warn!(%error, "the server did not apply the playlist edit");
                self.reload_playlist_if_open(playlist);
            }
        }
        Change::Visible
    }

    fn handle_playlist_deleted(&mut self, playlist: &PlaylistId, tx: &mut Tx) {
        self.save_playlist_sort(playlist.clone(), PlaylistSort::default());
        let open = self
            .browser()
            .and_then(|browser| browser.playlist.as_ref())
            .map(|page| page.playlist.clone());
        if open.as_ref() == Some(playlist) {
            self.show_view(LibraryView::Albums, tx);
        }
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

#[cfg(test)]
mod tests;

pub(super) fn move_entry<T>(entries: &mut Vec<T>, from: usize, to: usize) {
    if from >= entries.len() || to >= entries.len() || from == to {
        return;
    }
    let entry = entries.remove(from);
    entries.insert(to, entry);
}
