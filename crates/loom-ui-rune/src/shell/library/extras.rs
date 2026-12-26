use std::sync::Arc;

use loom_subsonic::SubsonicError;

use super::PageId;
use crate::background::{Change, Task};
use crate::shell::Shell;

const FOLDERS_PROBE_TASK: &str = "loom-folders-probe";
const RADIO_PROBE_TASK: &str = "loom-radio-probe";
const PODCASTS_PROBE_TASK: &str = "loom-podcasts-probe";

#[derive(Default)]
pub struct LibraryExtras {
    folders: bool,
    radio: bool,
    podcasts: bool,
    folders_task: Option<Task>,
    radio_task: Option<Task>,
    podcasts_task: Option<Task>,
}

impl LibraryExtras {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            folders: false,
            radio: false,
            podcasts: false,
            folders_task: None,
            radio_task: None,
            podcasts_task: None,
        }
    }

    #[must_use]
    pub const fn folders_available(&self) -> bool {
        self.folders
    }

    #[must_use]
    pub const fn radio_available(&self) -> bool {
        self.radio
    }

    #[must_use]
    pub const fn podcasts_available(&self) -> bool {
        self.podcasts
    }
}

impl Shell {
    pub(crate) fn load_library_extras(&mut self) {
        let Some((owner, library)) = self
            .browser()
            .map(|browser| (browser.id, Arc::clone(&browser.library)))
        else {
            return;
        };
        let background = self.background.clone();

        let probe = Arc::clone(&library);
        let radio = background.run(
            RADIO_PROBE_TASK,
            move || probe.radio_stations().map(|_| ()),
            move |shell, result, _| shell.finish_radio_probe(owner, result),
        );
        let podcasts = background.run(
            PODCASTS_PROBE_TASK,
            move || library.podcast_channels().map(|_| ()),
            move |shell, result, _| shell.finish_podcasts_probe(owner, result),
        );

        let radio = match radio {
            Ok(task) => Some(task),
            Err(error) => {
                tracing::warn!(%error, "could not check radio stations");
                None
            }
        };
        let podcasts = match podcasts {
            Ok(task) => Some(task),
            Err(error) => {
                tracing::warn!(%error, "could not check podcasts");
                None
            }
        };
        let Some(browser) = self.browser_owned_mut(owner) else {
            return;
        };
        browser.extras.radio_task = radio;
        browser.extras.podcasts_task = podcasts;
        self.probe_folders(owner);
    }

    pub(crate) fn probe_folders(&mut self, owner: PageId) {
        let Some(library) = self
            .browser_owned(owner)
            .map(|browser| Arc::clone(&browser.library))
        else {
            return;
        };
        let background = self.background.clone();
        let scheduled = background.run(
            FOLDERS_PROBE_TASK,
            move || library.folder_index().map(|_| ()),
            move |shell, result, _| shell.finish_folders_probe(owner, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.extras.folders_task = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not check folder browsing"),
        }
    }

    fn finish_folders_probe(&mut self, owner: PageId, result: Result<(), SubsonicError>) -> Change {
        match result {
            Ok(()) => {}
            Err(error) => {
                tracing::debug!(%error, "the server does not browse by folder");
                return Change::Silent;
            }
        }
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        if browser.extras.folders {
            return Change::Silent;
        }
        browser.extras.folders = true;
        Change::Visible
    }

    fn finish_radio_probe(&mut self, owner: PageId, result: Result<(), SubsonicError>) -> Change {
        match result {
            Ok(()) => {}
            Err(error) => {
                tracing::debug!(%error, "the server does not list radio stations");
                return Change::Silent;
            }
        }
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        if browser.extras.radio {
            return Change::Silent;
        }
        browser.extras.radio = true;
        Change::Visible
    }

    fn finish_podcasts_probe(
        &mut self,
        owner: PageId,
        result: Result<(), SubsonicError>,
    ) -> Change {
        match result {
            Ok(()) => {}
            Err(error) => {
                tracing::debug!(%error, "the server does not list podcasts");
                return Change::Silent;
            }
        }
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        if browser.extras.podcasts {
            return Change::Silent;
        }
        browser.extras.podcasts = true;
        Change::Visible
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use loom_domain::Settings;

    use super::FOLDERS_PROBE_TASK;
    use crate::fixtures::{FakeConnector, FakeLibrary, MemorySettings, saved_server};
    use crate::shell::Startup;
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
    fn an_entry_appears_when_its_probe_reports_availability() {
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
        };
        let store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
        let (mut runtime, executor) = manual_runtime(startup, connection, store);
        executor.hold(FOLDERS_PROBE_TASK);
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
                browser.extras.folders = false;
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
