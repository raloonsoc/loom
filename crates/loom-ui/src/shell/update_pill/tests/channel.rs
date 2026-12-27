use std::sync::Arc;
use std::sync::atomic::Ordering;

use loom_domain::{Settings, UpdateChannel};
use rune::Runtime;

use super::super::view::UPDATE_PILL_ID;
use super::super::{PREPARE_UPDATE_TASK, UPDATE_CHECK_TASK, short_version};
use super::settings_page::{open_page, open_page_with};
use super::{FakeUpdater, NIGHTLY, has_label};
use crate::background::manual::ManualExecutor;
use crate::fixtures::MemorySettings;
use crate::shell::Shell;
use crate::shell::test_support::{click, pump, settle};

const SWITCH_ID: &str = "settings-nightly-builds";
const CHECK_ID: &str = "settings-check-updates";
const INSTALL_ID: &str = "settings-install-update";
const SWITCH_LABEL: &str = "Nightly builds";
const NIGHTLY_AVAILABLE: &str = "Version 0.2.1-nightly.20261227 is available";
const STABLE_AVAILABLE: &str = "Version 0.2.0 is available";
const NIGHTLY_INSTALL: &str = "Update to nightly";
const INSTALL_FAILED: &str = "Version 0.2.1-nightly.20261227 could not be installed";
const UP_TO_DATE: &str = "Loom is up to date";

struct Page {
    runtime: Runtime<Shell>,
    executor: Arc<ManualExecutor>,
    store: Arc<MemorySettings>,
}

impl Page {
    fn open(updater: &Arc<FakeUpdater>, update_channel: UpdateChannel) -> Self {
        let store = Arc::new(MemorySettings::default());
        let settings = Settings {
            update_channel,
            ..Settings::default()
        };
        let (runtime, executor) =
            open_page_with(Some(updater.clone()), settings, Arc::clone(&store));
        Self {
            runtime,
            executor,
            store,
        }
    }

    fn press(&mut self, id: &str) {
        click(&mut self.runtime, id);
        pump(&mut self.runtime, &self.executor);
        settle(&mut self.runtime);
    }

    fn saved_channel(&self) -> Option<UpdateChannel> {
        self.store.saved().map(|settings| settings.update_channel)
    }
}

fn nightly_updater() -> Arc<FakeUpdater> {
    let updater = Arc::new(FakeUpdater::default());
    updater.nightly_published.store(true, Ordering::Relaxed);
    updater
}

#[test]
fn turning_nightly_builds_on_saves_it_and_checks_at_once() {
    let updater = nightly_updater();
    let mut page = Page::open(&updater, UpdateChannel::Stable);
    assert!(has_label(&page.runtime, SWITCH_LABEL));
    assert!(has_label(&page.runtime, UP_TO_DATE));

    page.press(SWITCH_ID);

    assert_eq!(page.saved_channel(), Some(UpdateChannel::Nightly));
    assert_eq!(
        updater.checked_channels(),
        [UpdateChannel::Stable, UpdateChannel::Nightly]
    );
    assert!(has_label(&page.runtime, NIGHTLY_AVAILABLE));
    assert!(has_label(&page.runtime, NIGHTLY_INSTALL));
    assert!(page.runtime.presented(UPDATE_PILL_ID).is_some());
}

#[test]
fn a_saved_nightly_channel_is_checked_from_the_start() {
    let updater = nightly_updater();

    let page = Page::open(&updater, UpdateChannel::Nightly);

    assert_eq!(updater.checked_channels(), [UpdateChannel::Nightly]);
    assert!(has_label(&page.runtime, NIGHTLY_AVAILABLE));
}

#[test]
fn turning_nightly_builds_off_drops_the_nightly_update() {
    let updater = nightly_updater();
    let mut page = Page::open(&updater, UpdateChannel::Nightly);

    page.press(SWITCH_ID);

    assert_eq!(page.saved_channel(), Some(UpdateChannel::Stable));
    assert!(has_label(&page.runtime, UP_TO_DATE));
    assert!(page.runtime.presented(UPDATE_PILL_ID).is_none());
    assert!(page.runtime.presented(INSTALL_ID).is_none());
}

#[test]
fn the_late_result_of_the_previous_channel_is_ignored() {
    let updater = nightly_updater();
    let mut page = Page::open(&updater, UpdateChannel::Nightly);
    page.executor.hold(UPDATE_CHECK_TASK);
    click(&mut page.runtime, CHECK_ID);
    click(&mut page.runtime, SWITCH_ID);

    updater.nightly_published.store(false, Ordering::Relaxed);
    updater.published.store(true, Ordering::Relaxed);
    page.executor.release();
    pump(&mut page.runtime, &page.executor);

    assert_eq!(
        updater.checked_channels(),
        [UpdateChannel::Nightly, UpdateChannel::Stable]
    );
    assert!(has_label(&page.runtime, STABLE_AVAILABLE));
    assert!(!has_label(&page.runtime, NIGHTLY_AVAILABLE));
}

#[test]
fn a_result_that_arrived_but_was_not_applied_is_ignored_after_switching() {
    let updater = nightly_updater();
    let mut page = Page::open(&updater, UpdateChannel::Nightly);
    click(&mut page.runtime, CHECK_ID);
    page.executor.run_pending();
    page.executor.hold(UPDATE_CHECK_TASK);

    page.runtime
        .update(|shell, _| shell.switch_update_channel(UpdateChannel::Stable));
    settle(&mut page.runtime);

    assert!(page.runtime.presented(UPDATE_PILL_ID).is_none());
}

#[test]
fn switching_channel_drops_a_failed_install() {
    let updater = nightly_updater();
    updater.prepare_fails.store(true, Ordering::Relaxed);
    let mut page = Page::open(&updater, UpdateChannel::Nightly);
    page.press(INSTALL_ID);
    assert!(has_label(&page.runtime, INSTALL_FAILED));

    page.press(SWITCH_ID);

    assert!(!has_label(&page.runtime, INSTALL_FAILED));
    assert!(page.runtime.presented(UPDATE_PILL_ID).is_none());
}

#[test]
fn the_channel_cannot_change_while_an_update_is_being_prepared() {
    let updater = nightly_updater();
    let mut page = Page::open(&updater, UpdateChannel::Nightly);
    page.executor.hold(PREPARE_UPDATE_TASK);
    click(&mut page.runtime, INSTALL_ID);
    settle(&mut page.runtime);

    click(&mut page.runtime, SWITCH_ID);
    settle(&mut page.runtime);

    assert_eq!(page.saved_channel(), None);
    assert_eq!(updater.checked_channels(), [UpdateChannel::Nightly]);
    assert!(page.runtime.presented(UPDATE_PILL_ID).is_some());
}

#[test]
fn a_copy_that_cannot_update_itself_has_no_nightly_switch() {
    let (runtime, _) = open_page(None);

    assert!(!has_label(&runtime, SWITCH_LABEL));
    assert!(runtime.presented(SWITCH_ID).is_none());
}

#[test]
fn the_navigation_shortens_a_nightly_version() {
    assert_eq!(short_version(NIGHTLY), "nightly");
    assert_eq!(short_version("0.2.0"), "v0.2.0");
}
