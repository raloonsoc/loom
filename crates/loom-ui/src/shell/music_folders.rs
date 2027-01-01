use std::sync::Arc;

use loom_domain::{MusicFolder, MusicFolderId, ServerId};
use loom_subsonic::SubsonicError;

use super::library::{AlbumSlot, PageId};
use super::saves::Saves;
use super::sidebar::LibraryView;
use super::{Screen, Shell};
use crate::background::{Change, Task};
use crate::{MusicLibrary, SettingsStore};

const MIN_CHOOSABLE_FOLDERS: usize = 2;
const MUSIC_FOLDERS_TASK: &str = "loom-music-folders";

pub struct MusicFolders {
    library: Arc<dyn MusicLibrary>,
    store: Arc<dyn SettingsStore>,
    saves: Saves,
    server: ServerId,
    folders: Vec<MusicFolder>,
    pub chosen: Option<MusicFolderId>,
    loading: Option<Task>,
}

impl MusicFolders {
    pub(super) fn new(
        library: Arc<dyn MusicLibrary>,
        store: Arc<dyn SettingsStore>,
        saves: Saves,
        server: ServerId,
        chosen: Option<MusicFolderId>,
    ) -> Self {
        Self {
            library,
            store,
            saves,
            server,
            folders: Vec::new(),
            chosen,
            loading: None,
        }
    }

    #[must_use]
    pub fn choices(&self) -> &[MusicFolder] {
        if self.folders.len() < MIN_CHOOSABLE_FOLDERS {
            return &[];
        }
        &self.folders
    }

    fn choose(&mut self, folder: Option<MusicFolderId>) -> bool {
        if self.chosen == folder {
            return false;
        }
        self.library.set_music_folder(folder.clone());
        self.chosen.clone_from(&folder);
        let store = Arc::clone(&self.store);
        let server = self.server.clone();
        self.saves.push(move || {
            if let Err(error) = store.save_music_folder(&server, folder.as_ref()) {
                tracing::warn!(%error, "could not save the chosen music folder");
            }
        });
        true
    }
}

impl Shell {
    pub(crate) fn load_music_folders(&mut self) {
        let Some((owner, library)) = self
            .browser()
            .map(|browser| (browser.id, Arc::clone(&browser.folders.library)))
        else {
            return;
        };
        let background = self.background.clone();
        let scheduled = background.run(
            MUSIC_FOLDERS_TASK,
            move || library.music_folders(),
            move |shell, result, _| shell.finish_music_folders(owner, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.folders.loading = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not load the music folders"),
        }
    }

    fn finish_music_folders(
        &mut self,
        owner: PageId,
        result: Result<Vec<MusicFolder>, SubsonicError>,
    ) -> Change {
        let loaded = match result {
            Ok(loaded) => loaded,
            Err(error) => {
                tracing::debug!(%error, "the server does not list music folders");
                return Change::Silent;
            }
        };
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        browser.folders.folders = loaded;
        browser.folders.loading = None;
        Change::Visible
    }

    pub fn choose_music_folder(&mut self, folder: Option<MusicFolderId>) {
        let Some(owner) = self.browser().map(|browser| browser.id) else {
            return;
        };
        let changed = self.browser_owned_mut(owner).is_some_and(|browser| {
            let changed = browser.folders.choose(folder.clone());
            if changed {
                browser.home.forget_featured();
            }
            changed
        });
        if !changed {
            return;
        }
        if let Screen::Library { server, .. } = &mut self.screen {
            server.music_folder = folder;
        } else {
            return;
        }
        self.reload_catalog(owner);
    }

    pub(crate) fn reload_catalog(&mut self, owner: PageId) {
        let Some((albums_page, filtered_page)) = self.browser_owned(owner).map(|browser| {
            (
                browser.view_page(LibraryView::Albums).map(|page| page.id),
                browser.filtered.as_ref().map(|page| page.id),
            )
        }) else {
            return;
        };
        if let Some(page) = albums_page {
            self.refresh_album_list(owner, AlbumSlot::View(LibraryView::Albums), page);
        }
        if let Some(page) = filtered_page {
            self.refresh_album_list(owner, AlbumSlot::Filtered, page);
        }
        self.reload_home_at(std::time::SystemTime::now());
        self.load_artists();
        self.show_folder_root(owner);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use loom_domain::{MusicFolderId, Settings};
    use rune::Runtime;

    use crate::background::manual::ManualExecutor;
    use crate::fixtures::{FakeConnector, FakeLibrary, MemorySettings, saved_server};
    use crate::shell::sidebar::LibraryView;
    use crate::shell::test_support::{manual_runtime, open_library, pump, settle};
    use crate::shell::{Screen, Shell, Startup};
    use crate::{ServerConnector, SettingsStore};

    type Opened = (
        Runtime<Shell>,
        Arc<ManualExecutor>,
        Arc<FakeConnector>,
        Arc<MemorySettings>,
    );

    fn open_with_store(library: FakeLibrary) -> Option<Opened> {
        let connector = Arc::new(FakeConnector::with_library(library));
        let connection: Arc<dyn ServerConnector> = Arc::clone(&connector) as _;
        let store = Arc::new(MemorySettings::default());
        let settings_store: Arc<dyn SettingsStore> = Arc::clone(&store) as _;
        let server = saved_server().ok()?;
        let startup = Startup {
            saved_server: Some(server),
            settings: Settings::default(),
            output_device: None,
            updater: None,
            media: None,
        };
        let (mut runtime, executor) = manual_runtime(startup, connection, settings_store);
        pump(&mut runtime, &executor);
        settle(&mut runtime);
        Some((runtime, executor, connector, store))
    }

    fn folder_ids(runtime: &Runtime<Shell>) -> Option<(MusicFolderId, MusicFolderId)> {
        let browser = runtime.state.browser()?;
        let folders = browser.folders.choices();
        Some((folders.first()?.id.clone(), folders.get(1)?.id.clone()))
    }

    fn albums_count(runtime: &Runtime<Shell>) -> Option<usize> {
        let browser = runtime.state.browser()?;
        Some(
            browser
                .view_page(LibraryView::Albums)?
                .albums
                .as_ref()?
                .albums
                .len(),
        )
    }

    fn server_id(runtime: &Runtime<Shell>) -> Option<loom_domain::ServerId> {
        match &runtime.state.screen {
            Screen::Library { server, .. } => Some(server.id.clone()),
            Screen::Connect(_) => None,
        }
    }

    fn server_music_folder(runtime: &Runtime<Shell>) -> Option<MusicFolderId> {
        match &runtime.state.screen {
            Screen::Library { server, .. } => server.music_folder.clone(),
            Screen::Connect(_) => None,
        }
    }

    #[test]
    fn choices_need_at_least_two_folders() {
        let Some((runtime, _executor, _connector)) =
            open_library(FakeLibrary::default(), Settings::default())
        else {
            unreachable!("the test setup is available");
        };
        let browser = runtime.state.browser();
        assert!(browser.is_some_and(|browser| browser.folders.choices().is_empty()));

        let Some((runtime, _executor, _connector, _store)) =
            open_with_store(FakeLibrary::with_music_folders())
        else {
            unreachable!("the test setup is available");
        };
        let browser = runtime.state.browser();
        assert_eq!(
            browser.map(|browser| browser.folders.choices().len()),
            Some(2)
        );
    }

    #[test]
    fn choosing_a_folder_updates_library_server_saves_and_reloads_catalog() {
        let Some((mut runtime, executor, connector, store)) =
            open_with_store(FakeLibrary::with_music_folders())
        else {
            unreachable!("the test setup is available");
        };
        let Some((first, second)) = folder_ids(&runtime) else {
            unreachable!("the test setup is available");
        };
        let Some(server) = server_id(&runtime) else {
            unreachable!("the test setup is available");
        };
        assert_eq!(albums_count(&runtime), Some(3));

        runtime.update(|shell, _| shell.choose_music_folder(Some(second.clone())));
        settle(&mut runtime);
        assert_eq!(
            runtime
                .state
                .browser()
                .and_then(|browser| browser.folders.chosen.clone()),
            Some(second.clone())
        );
        assert_eq!(
            connector.library.extras.chosen_folder(),
            Some(second.clone())
        );
        assert_eq!(server_music_folder(&runtime), Some(second.clone()));
        assert_eq!(store.saved_music_folders(), Vec::new());
        pump(&mut runtime, &executor);
        assert_eq!(
            store.saved_music_folders(),
            vec![(server.clone(), Some(second.clone()))]
        );
        assert_eq!(albums_count(&runtime), Some(1));

        runtime.update(|shell, _| shell.choose_music_folder(None));
        pump(&mut runtime, &executor);
        assert_eq!(server_music_folder(&runtime), None);
        assert_eq!(
            store.saved_music_folders().last(),
            Some(&(server.clone(), None))
        );
        assert_eq!(albums_count(&runtime), Some(3));

        let saved = store.saved_music_folders().len();
        runtime.update(|shell, _| shell.choose_music_folder(Some(first.clone())));
        runtime.update(|shell, _| shell.choose_music_folder(None));
        runtime.update(|shell, _| shell.choose_music_folder(Some(second.clone())));
        assert_eq!(store.saved_music_folders().len(), saved);
        pump(&mut runtime, &executor);
        let saved = store.saved_music_folders();
        assert_eq!(
            saved.get(saved.len() - 3..),
            Some(
                [
                    (server.clone(), Some(first)),
                    (server.clone(), None),
                    (server.clone(), Some(second.clone())),
                ]
                .as_slice()
            )
        );
        assert_eq!(albums_count(&runtime), Some(1));

        let requests = connector.library.album_requests().len();
        let saved = store.saved_music_folders().len();
        runtime.update(|shell, _| shell.choose_music_folder(Some(second)));
        pump(&mut runtime, &executor);
        assert_eq!(store.saved_music_folders().len(), saved);
        assert_eq!(connector.library.album_requests().len(), requests);
    }
}
