use std::sync::Arc;

use gpui_kit::{AppContext, Context, EventEmitter, Task};
use loom_domain::{MusicFolder, MusicFolderId, ServerId};

use super::AppShell;
use super::Screen;
use super::album_grid::AlbumGrid;
use super::artist_grid::ArtistGrid;
use super::browse_list::BrowseList;
use super::folder_view::FolderView;
use super::home::HomePage;
use super::library::LibraryContent;
use crate::music_library::MusicLibrary;
use crate::settings_store::SettingsStore;

const MIN_CHOOSABLE_FOLDERS: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ScopeChanged(pub(super) Option<MusicFolderId>);

pub(super) struct MusicFolders {
    library: Arc<dyn MusicLibrary>,
    store: Arc<dyn SettingsStore>,
    server: ServerId,
    folders: Vec<MusicFolder>,
    pub(super) chosen: Option<MusicFolderId>,
    _loading: Task<()>,
    saving: Option<Task<()>>,
}

impl EventEmitter<ScopeChanged> for MusicFolders {}

impl MusicFolders {
    pub(super) fn new(
        library: Arc<dyn MusicLibrary>,
        store: Arc<dyn SettingsStore>,
        (server, chosen): (ServerId, Option<MusicFolderId>),
        cx: &mut Context<Self>,
    ) -> Self {
        let fetching = Arc::clone(&library);
        let loading = cx.spawn(async move |folders, cx| {
            let result = cx
                .background_spawn(async move { fetching.music_folders() })
                .await;
            let loaded = match result {
                Ok(loaded) => loaded,
                Err(error) => {
                    tracing::debug!(%error, "the server does not list music folders");
                    return;
                }
            };
            if folders
                .update(cx, |folders, cx| {
                    folders.folders = loaded;
                    cx.notify();
                })
                .is_err()
            {
                tracing::debug!("the music folders closed before they loaded");
            }
        });
        Self {
            library,
            store,
            server,
            folders: Vec::new(),
            chosen,
            _loading: loading,
            saving: None,
        }
    }

    pub(super) fn choices(&self) -> &[MusicFolder] {
        if self.folders.len() < MIN_CHOOSABLE_FOLDERS {
            return &[];
        }
        &self.folders
    }

    pub(super) fn choose(&mut self, folder: Option<MusicFolderId>, cx: &mut Context<Self>) {
        if self.chosen == folder {
            return;
        }
        self.library.set_music_folder(folder.clone());
        self.chosen.clone_from(&folder);
        self.save(folder.clone(), cx);
        cx.emit(ScopeChanged(folder));
        cx.notify();
    }

    fn save(&mut self, folder: Option<MusicFolderId>, cx: &Context<Self>) {
        let (store, server) = (Arc::clone(&self.store), self.server.clone());
        let previous = self.saving.take();
        self.saving = Some(cx.background_spawn(async move {
            if let Some(previous) = previous {
                previous.await;
            }
            if let Err(error) = store.save_music_folder(&server, folder.as_ref()) {
                tracing::warn!(%error, "could not save the chosen music folder");
            }
        }));
    }
}

impl AppShell {
    pub(super) fn change_library_scope(
        &mut self,
        ScopeChanged(folder): &ScopeChanged,
        cx: &mut Context<Self>,
    ) {
        let Screen::Library {
            server,
            content: LibraryContent::Ready(_),
            ..
        } = &mut self.screen
        else {
            return;
        };
        server.music_folder.clone_from(folder);
        self.reload_catalog(cx);
    }

    pub(super) fn reload_catalog(&mut self, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        browser.grid.update(cx, AlbumGrid::refresh);
        browser.artists.update(cx, ArtistGrid::reload);
        browser.genres.update(cx, BrowseList::reload);
        browser.decades.update(cx, BrowseList::reload);
        browser.home.update(cx, HomePage::reload);
        browser.extras.folder_view.update(cx, FolderView::show_root);
        if let Some((grid, _)) = &browser.filtered {
            grid.update(cx, AlbumGrid::refresh);
        }
        cx.notify();
    }
}
