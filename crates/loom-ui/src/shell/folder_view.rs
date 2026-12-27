use std::sync::Arc;

use loom_domain::{Folder, FolderContents, PlaybackState, TrackId};
use loom_subsonic::SubsonicError;

use super::Shell;
use super::library::PageId;
use super::track_table::{TableHeight, TrackTable};
use crate::background::{Change, Task};

pub(super) const BACK_ID: &str = "folder-back";
pub(super) const PLAY_FOLDER_ID: &str = "folder-play";
pub(super) const FOLDER_LOAD_TASK: &str = "loom-folder-load";
const TRACKS_LIST_ID: &str = "folder-track";
const FOLDER_ROW_PREFIX: &str = "folder-entry";
const ROOT_TITLE: &str = "Folders";
const BACK_LABEL: &str = "Back";
const PLAY_LABEL: &str = "Play";
const FOLDERS_HEADING: &str = "Folders";
const SONGS_HEADING: &str = "Songs";
const SUMMARY_SEPARATOR: &str = " · ";
const FOLDER_NOUNS: (&str, &str) = ("folder", "folders");
const SONG_NOUNS: (&str, &str) = ("song", "songs");

pub(super) fn folder_row_id(index: usize) -> String {
    format!("{FOLDER_ROW_PREFIX}-{index}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum FolderLoad {
    Loading,
    Ready(Vec<Folder>),
    Failed,
}

pub(crate) struct FolderView {
    tracks: TrackTable,
    path: Vec<Folder>,
    state: FolderLoad,
    available: bool,
    loading: Option<Task>,
    request: u64,
}

impl FolderView {
    pub fn set_now_playing(&mut self, now_playing: Option<(TrackId, PlaybackState)>) {
        self.tracks.set_now_playing(now_playing);
    }

    pub(super) fn new() -> Self {
        Self {
            tracks: TrackTable::new(TRACKS_LIST_ID, TableHeight::Content).with_covers(),
            path: Vec::new(),
            state: FolderLoad::Loading,
            available: false,
            loading: None,
            request: 0,
        }
    }

    pub(super) const fn available(&self) -> bool {
        self.available
    }

    #[cfg(test)]
    pub(super) fn set_available(&mut self, available: bool) {
        self.available = available;
    }

    #[cfg(test)]
    pub(super) fn shown(&self) -> Option<(Vec<String>, Vec<String>)> {
        let FolderLoad::Ready(folders) = &self.state else {
            return None;
        };
        Some((
            folders.iter().map(|folder| folder.name.clone()).collect(),
            self.tracks
                .tracks()
                .iter()
                .map(|track| track.title.clone())
                .collect(),
        ))
    }
}

fn counted(count: usize, nouns: (&str, &str)) -> String {
    let (singular, plural) = nouns;
    let noun = if count == 1 { singular } else { plural };
    format!("{count} {noun}")
}

fn summary(folders: usize, songs: usize) -> String {
    [(folders, FOLDER_NOUNS), (songs, SONG_NOUNS)]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, nouns)| counted(count, nouns))
        .collect::<Vec<_>>()
        .join(SUMMARY_SEPARATOR)
}

impl Shell {
    pub(super) fn reload_folders(&mut self) {
        let Some(owner) = self.browser().map(|browser| browser.id) else {
            return;
        };
        self.load_folder(owner);
    }

    pub(super) fn show_folder_root(&mut self, owner: PageId) {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return;
        };
        browser.extras.folder_view.path.clear();
        self.show_folder_loading(owner);
    }

    pub(super) fn open_folder(&mut self, index: usize) {
        let Some(owner) = self.browser().map(|browser| browser.id) else {
            return;
        };
        let folder = self.browser_owned(owner).and_then(|browser| {
            let view = &browser.extras.folder_view;
            let FolderLoad::Ready(folders) = &view.state else {
                return None;
            };
            folders.get(index).cloned()
        });
        let Some(folder) = folder else {
            return;
        };
        if let Some(browser) = self.browser_owned_mut(owner) {
            browser.extras.folder_view.path.push(folder);
        }
        self.show_folder_loading(owner);
    }

    pub(super) fn folder_back(&mut self) {
        let Some(owner) = self.browser().map(|browser| browser.id) else {
            return;
        };
        let popped = self
            .browser_owned_mut(owner)
            .is_some_and(|browser| browser.extras.folder_view.path.pop().is_some());
        if !popped {
            return;
        }
        self.show_folder_loading(owner);
    }

    pub(super) fn play_folder(&mut self) {
        let Some(tracks) = self.browser().and_then(|browser| {
            let tracks = browser.extras.folder_view.tracks.tracks();
            (!tracks.is_empty()).then(|| tracks.to_vec())
        }) else {
            return;
        };
        self.play_tracks(tracks, 0);
    }

    fn show_folder_loading(&mut self, owner: PageId) {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return;
        };
        let view = &mut browser.extras.folder_view;
        view.state = FolderLoad::Loading;
        view.tracks.set_tracks(Vec::new());
        self.load_folder(owner);
    }

    fn load_folder(&mut self, owner: PageId) {
        let Some((library, directory, at_root, request)) =
            self.browser_owned_mut(owner).map(|browser| {
                let view = &mut browser.extras.folder_view;
                view.request = view.request.wrapping_add(1);
                let directory = view.path.last().map(|folder| folder.id.clone());
                let at_root = directory.is_none();
                (
                    Arc::clone(&browser.library),
                    directory,
                    at_root,
                    view.request,
                )
            })
        else {
            return;
        };
        let scheduled = self.background.run(
            FOLDER_LOAD_TASK,
            move || match directory {
                Some(directory) => library.music_directory(&directory),
                None => library.folder_index(),
            },
            move |shell, result, _| shell.finish_folder(owner, request, at_root, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.extras.folder_view.loading = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule opening the folder");
                if let Some(browser) = self.browser_owned_mut(owner) {
                    let view = &mut browser.extras.folder_view;
                    view.loading = None;
                    if view.request == request {
                        view.state = FolderLoad::Failed;
                    }
                }
            }
        }
    }

    fn finish_folder(
        &mut self,
        owner: PageId,
        request: u64,
        at_root: bool,
        result: Result<FolderContents, SubsonicError>,
    ) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        let view = &mut browser.extras.folder_view;
        if view.request != request {
            return Change::Silent;
        }
        view.loading = None;
        let FolderContents { folders, tracks } = match result {
            Ok(contents) => contents,
            Err(error) => {
                tracing::warn!(%error, "could not open the folder");
                view.state = FolderLoad::Failed;
                return Change::Visible;
            }
        };
        if at_root {
            view.available = true;
        }
        view.tracks.set_tracks(tracks);
        view.state = FolderLoad::Ready(folders);
        Change::Visible
    }
}

mod render;
pub(super) use render::render;
#[cfg(test)]
mod tests;
