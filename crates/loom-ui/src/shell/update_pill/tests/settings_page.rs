use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use loom_domain::Settings;
use rune::Runtime;

use super::super::view::UPDATE_PILL_ID;
use super::super::{PREPARE_UPDATE_TASK, UPDATE_CHECK_INTERVAL, UPDATE_CHECK_TASK};
use super::{BEFORE_INTERVAL, FakeUpdater, has_label};
use crate::Updater;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, MemorySettings, saved_server};
use crate::shell::Shell;
use crate::shell::test_support::{click, manual_runtime, pump, require_fixture, settle, startup};

const NAV_ENTRY_ID: &str = "settings-updates";
const SIDEBAR_SETTINGS_ID: &str = "sidebar-settings";
const CHECK_ID: &str = "settings-check-updates";
const INSTALL_ID: &str = "settings-install-update";
const INSTALLED: &str = concat!("v", env!("CARGO_PKG_VERSION"));
const UP_TO_DATE: &str = "Loom is up to date";
const CHECKING: &str = "Checking for updates…";
const AVAILABLE: &str = "Version 0.2.0 is available";
const INSTALLING: &str = "Downloading and installing version 0.2.0…";
const INSTALL_FAILED: &str = "Version 0.2.0 could not be installed";
const CHECK_FAILED: &str = "Could not check for updates";
const LAST_CHECK_FAILED: &str = "The last check failed.";
const SELF_UPDATE_UNAVAILABLE: &str = "This copy of Loom doesn't update itself.";
const EARLY: Duration = Duration::from_mins(5);

pub(super) fn open_page(
    updater: Option<Arc<dyn Updater>>,
) -> (Runtime<Shell>, Arc<ManualExecutor>) {
    open_page_with(
        updater,
        Settings::default(),
        Arc::new(MemorySettings::default()),
    )
}

pub(super) fn open_page_with(
    updater: Option<Arc<dyn Updater>>,
    settings: Settings,
    store: Arc<MemorySettings>,
) -> (Runtime<Shell>, Arc<ManualExecutor>) {
    let mut startup = startup();
    startup.settings = settings;
    startup.saved_server = Some(require_fixture(saved_server().ok()));
    startup.updater = updater;
    let (mut runtime, executor) =
        manual_runtime(startup, Arc::new(FakeConnector::default()), store);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    click(&mut runtime, SIDEBAR_SETTINGS_ID);
    click(&mut runtime, NAV_ENTRY_ID);
    settle(&mut runtime);
    (runtime, executor)
}

fn advance(runtime: &mut Runtime<Shell>, executor: &ManualExecutor, delta: Duration) {
    executor.advance(delta);
    pump(runtime, executor);
}

fn checks(updater: &FakeUpdater) -> usize {
    updater.checks.load(Ordering::Relaxed)
}

#[test]
fn the_navigation_and_the_page_show_the_installed_version() {
    let (runtime, _) = open_page(Some(Arc::new(FakeUpdater::default())));
    let shown = runtime
        .elements()
        .iter()
        .filter(|element| element.text.as_deref() == Some(INSTALLED))
        .count();
    assert_eq!(shown, 2);
    assert!(has_label(&runtime, UP_TO_DATE));
    assert!(runtime.presented(INSTALL_ID).is_none());
}

#[test]
fn a_copy_that_cannot_update_itself_offers_no_button() {
    let (runtime, _) = open_page(None);
    assert!(has_label(&runtime, SELF_UPDATE_UNAVAILABLE));
    assert!(has_label(&runtime, INSTALLED));
    assert!(runtime.presented(CHECK_ID).is_none());
    assert!(runtime.presented(INSTALL_ID).is_none());
}

#[test]
fn a_failed_check_says_it_failed() {
    let updater = Arc::new(FakeUpdater::default());
    updater.check_fails.store(true, Ordering::Relaxed);
    let (runtime, _) = open_page(Some(updater));
    assert!(has_label(&runtime, CHECK_FAILED));
    assert!(!has_label(&runtime, UP_TO_DATE));
}

#[test]
fn an_update_found_from_settings_appears_in_both_places() {
    let updater = Arc::new(FakeUpdater::default());
    let (mut runtime, executor) = open_page(Some(updater.clone()));
    assert!(runtime.presented(UPDATE_PILL_ID).is_none());

    updater.published.store(true, Ordering::Relaxed);
    click(&mut runtime, CHECK_ID);
    pump(&mut runtime, &executor);

    assert!(has_label(&runtime, AVAILABLE));
    assert!(runtime.presented(INSTALL_ID).is_some());
    assert!(runtime.presented(UPDATE_PILL_ID).is_some());
}

#[test]
fn a_periodic_check_result_appears_in_settings() {
    let updater = Arc::new(FakeUpdater::default());
    let (mut runtime, executor) = open_page(Some(updater.clone()));

    updater.published.store(true, Ordering::Relaxed);
    advance(&mut runtime, &executor, UPDATE_CHECK_INTERVAL);

    assert!(has_label(&runtime, AVAILABLE));
    assert!(runtime.presented(UPDATE_PILL_ID).is_some());
}

#[test]
fn a_check_cannot_start_while_another_is_running() {
    let updater = Arc::new(FakeUpdater::default());
    let (mut runtime, executor) = open_page(Some(updater.clone()));
    executor.hold(UPDATE_CHECK_TASK);
    click(&mut runtime, CHECK_ID);
    assert!(has_label(&runtime, CHECKING));
    click(&mut runtime, CHECK_ID);
    let pending = executor.pending();
    runtime.update(|shell, _| shell.check_for_updates());
    runtime.frame(0.0);
    assert_eq!(executor.pending(), pending);

    advance(&mut runtime, &executor, UPDATE_CHECK_INTERVAL);
    executor.release();
    pump(&mut runtime, &executor);

    assert_eq!(checks(&updater), 2);
    assert!(has_label(&runtime, UP_TO_DATE));
}

#[test]
fn a_manual_check_leaves_exactly_one_periodic_check() {
    let updater = Arc::new(FakeUpdater::default());
    let (mut runtime, executor) = open_page(Some(updater.clone()));
    advance(&mut runtime, &executor, EARLY);
    click(&mut runtime, CHECK_ID);
    pump(&mut runtime, &executor);
    assert_eq!(checks(&updater), 2);

    advance(
        &mut runtime,
        &executor,
        UPDATE_CHECK_INTERVAL.saturating_sub(BEFORE_INTERVAL),
    );
    assert_eq!(checks(&updater), 2);
    advance(&mut runtime, &executor, BEFORE_INTERVAL);
    assert_eq!(checks(&updater), 3);
    advance(&mut runtime, &executor, UPDATE_CHECK_INTERVAL);
    assert_eq!(checks(&updater), 4);
}

#[test]
fn a_failed_check_keeps_a_found_update_in_settings() {
    let updater = Arc::new(FakeUpdater::publishing());
    let (mut runtime, executor) = open_page(Some(updater.clone()));

    updater.check_fails.store(true, Ordering::Relaxed);
    click(&mut runtime, CHECK_ID);
    pump(&mut runtime, &executor);

    assert!(has_label(&runtime, AVAILABLE));
    assert!(has_label(&runtime, LAST_CHECK_FAILED));
    assert!(!has_label(&runtime, UP_TO_DATE));
    assert!(runtime.presented(INSTALL_ID).is_some());
    assert!(runtime.presented(UPDATE_PILL_ID).is_some());
}

#[test]
fn installing_from_settings_reports_progress_and_failure() {
    let updater = Arc::new(FakeUpdater::publishing());
    updater.prepare_fails.store(true, Ordering::Relaxed);
    let (mut runtime, executor) = open_page(Some(updater.clone()));
    executor.hold(PREPARE_UPDATE_TASK);
    click(&mut runtime, INSTALL_ID);
    settle(&mut runtime);
    assert!(has_label(&runtime, INSTALLING));
    assert!(runtime.presented(INSTALL_ID).is_none());
    let checked = checks(&updater);
    click(&mut runtime, CHECK_ID);
    executor.run_pending();
    assert_eq!(checks(&updater), checked);

    executor.release();
    pump(&mut runtime, &executor);
    assert!(has_label(&runtime, INSTALL_FAILED));

    click(&mut runtime, INSTALL_ID);
    pump(&mut runtime, &executor);
    assert_eq!(updater.preparations.load(Ordering::Relaxed), 2);
}
