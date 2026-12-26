use crate::shell::Shell;
use crate::shell::folder_view::FolderView;
use crate::shell::podcast_view::PodcastView;
use crate::shell::radio_view::RadioView;
use crate::shell::shares::Shares;

pub struct LibraryExtras {
    pub(crate) folder_view: FolderView,
    pub(crate) radio: RadioView,
    pub(crate) podcasts: PodcastView,
    pub(crate) shares: Shares,
}

impl Default for LibraryExtras {
    fn default() -> Self {
        Self::new()
    }
}

impl LibraryExtras {
    #[must_use]
    pub fn new() -> Self {
        Self {
            folder_view: FolderView::new(),
            radio: RadioView::new(),
            podcasts: PodcastView::new(),
            shares: Shares::new(),
        }
    }

    #[must_use]
    pub const fn folders_available(&self) -> bool {
        self.folder_view.available()
    }

    #[must_use]
    pub const fn radio_available(&self) -> bool {
        self.radio.available()
    }

    #[must_use]
    pub const fn podcasts_available(&self) -> bool {
        self.podcasts.available()
    }
}

impl Shell {
    pub(crate) fn load_library_extras(&mut self) {
        let Some(owner) = self.browser().map(|browser| browser.id) else {
            return;
        };
        self.reload_radio();
        self.reload_podcasts();
        self.reload_shares();
        self.show_folder_root(owner);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use loom_domain::Settings;

    use crate::fixtures::{FakeConnector, FakeLibrary, MemorySettings, saved_server};
    use crate::shell::Startup;
    use crate::shell::folder_view::FOLDER_LOAD_TASK;
    use crate::shell::sidebar::LibraryView;
    use crate::shell::test_support::{manual_runtime, open_library, pump, settle};
    use crate::{ServerConnector, SettingsStore};

    #[test]
    fn server_specific_entries_are_offered_only_when_supported() {
        let cases = [
            (FakeLibrary::without_folder_browsing(), LibraryView::Folders),
            (FakeLibrary::without_radio(), LibraryView::Radio),
            (FakeLibrary::without_podcasts(), LibraryView::Podcasts),
        ];
        for (library, hidden) in cases {
            let Some((runtime, _executor, _connector)) = open_library(library, Settings::default())
            else {
                unreachable!("the test setup is available");
            };
            assert!(
                runtime.find(hidden.entry_id()).is_none(),
                "{} is hidden",
                hidden.label()
            );
            assert!(
                runtime.find(LibraryView::Albums.entry_id()).is_some(),
                "regular entries stay offered"
            );
        }
    }

    #[test]
    fn an_entry_appears_when_its_folder_load_succeeds() {
        let connector = Arc::new(FakeConnector::with_library(FakeLibrary::default()));
        let connection: Arc<dyn ServerConnector> = connector;
        let Some(server) = saved_server().ok() else {
            unreachable!("the test setup is available");
        };
        let startup = Startup {
            saved_server: Some(server),
            settings: Settings::default(),
            output_device: None,
            updater: None,
            media: None,
        };
        let store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
        let (mut runtime, executor) = manual_runtime(startup, connection, store);
        executor.hold(FOLDER_LOAD_TASK);
        pump(&mut runtime, &executor);
        settle(&mut runtime);
        assert!(runtime.find(LibraryView::Folders.entry_id()).is_none());
        assert!(runtime.find(LibraryView::Albums.entry_id()).is_some());

        executor.release();
        runtime.frame(0.0);
        pump(&mut runtime, &executor);
        settle(&mut runtime);
        assert!(runtime.find(LibraryView::Folders.entry_id()).is_some());
    }

    #[test]
    fn folders_are_checked_again_when_the_catalog_reloads() {
        let Some((mut runtime, executor, _connector)) =
            open_library(FakeLibrary::default(), Settings::default())
        else {
            unreachable!("the test setup is available");
        };
        runtime.update(|shell, _| {
            if let Some(browser) = shell.browser_mut() {
                browser.extras.folder_view.set_available(false);
            }
        });
        settle(&mut runtime);
        assert!(runtime.find(LibraryView::Folders.entry_id()).is_none());

        runtime.update(|shell, _| {
            if let Some(owner) = shell.browser().map(|browser| browser.id) {
                shell.reload_catalog(owner);
            }
        });
        pump(&mut runtime, &executor);
        settle(&mut runtime);
        assert!(runtime.find(LibraryView::Folders.entry_id()).is_some());
    }
}
