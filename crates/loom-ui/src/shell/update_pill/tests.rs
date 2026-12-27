mod channel;
mod settings_page;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use loom_cache::CacheError;
use loom_domain::{MusicFolderId, OutputDeviceId, ServerId, Settings, Theme, UpdateChannel};
use loom_update::{AppVersion, AvailableUpdate, PreparedUpdate, Sha256Digest, UpdateError};
use rune::{CloseResponse, QuitReason, QuitResponse, Runtime, Shell as RuneShell};

use super::view::UPDATE_PILL_ID;
use super::{PREPARE_UPDATE_TASK, UPDATE_CHECK_INTERVAL, UPDATE_CHECK_TASK};
use crate::background::manual::ManualExecutor;
use crate::fixtures::FakeConnector;
use crate::shell::Shell;
use crate::shell::saves::SAVE_WORKER_TASK;
use crate::shell::test_support::{click, manual_runtime, pump, startup};
use crate::shell::window_close::QUIT_SAVE_TIMEOUT;
use crate::{SettingsStore, Updater};

const BEFORE_INTERVAL: Duration = Duration::from_secs(1);
const NEXT: AppVersion = AppVersion::new(0, 2, 0);
const NIGHTLY: &str = "0.2.1-nightly.20261227";

#[derive(Default)]
struct FakeUpdater {
    published: AtomicBool,
    check_fails: AtomicBool,
    prepare_fails: AtomicBool,
    nightly_published: AtomicBool,
    checks: AtomicUsize,
    channels: Mutex<Vec<UpdateChannel>>,
    preparations: AtomicUsize,
    events: Mutex<Vec<Event>>,
}

#[derive(Debug, PartialEq, Eq)]
enum Event {
    Saved,
    Applied(AppVersion),
    Closed,
}

impl FakeUpdater {
    fn publishing() -> Self {
        Self {
            published: AtomicBool::new(true),
            ..Self::default()
        }
    }

    fn checked_channels(&self) -> Vec<UpdateChannel> {
        self.channels
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn record(&self, event: Event) {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(event);
    }

    fn assert_events(&self, expected: &[Event]) {
        assert_eq!(
            *self.events.lock().unwrap_or_else(PoisonError::into_inner),
            expected
        );
    }
}

impl Updater for FakeUpdater {
    fn check(&self, channel: UpdateChannel) -> Result<Option<AvailableUpdate>, UpdateError> {
        self.checks.fetch_add(1, Ordering::Relaxed);
        self.channels
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(channel);
        if self.check_fails.load(Ordering::Relaxed) {
            return Err(UpdateError::MissingDigest("Loom-setup.exe".to_owned()));
        }
        if channel == UpdateChannel::Nightly && self.nightly_published.load(Ordering::Relaxed) {
            return Ok(Some(nightly_release()));
        }
        Ok(self.published.load(Ordering::Relaxed).then(next_release))
    }

    fn prepare(&self, update: &AvailableUpdate) -> Result<PreparedUpdate, UpdateError> {
        self.preparations.fetch_add(1, Ordering::Relaxed);
        if self.prepare_fails.load(Ordering::Relaxed) {
            return Err(UpdateError::DigestMismatch);
        }
        Ok(PreparedUpdate {
            version: update.version,
            package: std::env::temp_dir().join("Loom-setup.exe"),
        })
    }

    fn apply(&self, prepared: &PreparedUpdate) -> Result<(), UpdateError> {
        self.record(Event::Applied(prepared.version));
        Ok(())
    }
}

impl SettingsStore for FakeUpdater {
    fn save(&self, _: &Settings) -> Result<(), CacheError> {
        self.record(Event::Saved);
        Ok(())
    }

    fn save_output_device(&self, _: Option<&OutputDeviceId>) -> Result<(), CacheError> {
        Ok(())
    }

    fn save_music_folder(&self, _: &ServerId, _: Option<&MusicFolderId>) -> Result<(), CacheError> {
        Ok(())
    }
}

fn next_release() -> AvailableUpdate {
    AvailableUpdate {
        version: NEXT,
        download_url: "https://example.com/Loom-setup.exe".to_owned(),
        digest: Sha256Digest::of(b"loom"),
    }
}

fn nightly_release() -> AvailableUpdate {
    AvailableUpdate {
        version: NIGHTLY
            .parse()
            .unwrap_or_else(|_| unreachable!("the nightly version is valid")),
        ..next_release()
    }
}

fn start_with(updater: &Arc<FakeUpdater>) -> (Runtime<Shell>, Arc<ManualExecutor>) {
    let mut startup = startup();
    startup.updater = Some(updater.clone());
    manual_runtime(startup, Arc::new(FakeConnector::default()), updater.clone())
}

fn open_with(updater: &Arc<FakeUpdater>) -> (Runtime<Shell>, Arc<ManualExecutor>) {
    let (mut runtime, executor) = start_with(updater);
    pump(&mut runtime, &executor);
    (runtime, executor)
}

#[test]
fn shows_a_new_release_inside_the_title_bar() {
    let updater = Arc::new(FakeUpdater::publishing());
    let (mut runtime, executor) = start_with(&updater);
    runtime.frame(0.0);
    let page_before = runtime.presented("connect-screen").map(|(rect, _)| rect);
    assert!(page_before.is_some());
    pump(&mut runtime, &executor);

    let ([_, top, _, height], _) = runtime
        .presented(UPDATE_PILL_ID)
        .unwrap_or_else(|| unreachable!("the available update is visible"));
    let ([_, bar_top, _, bar_height], _) = runtime
        .presented("title-bar")
        .unwrap_or_else(|| unreachable!("the title bar is visible"));
    assert!(top >= bar_top && top + height <= bar_top + bar_height);
    assert_eq!(
        runtime.presented("connect-screen").map(|(rect, _)| rect),
        page_before
    );
}

fn has_label(runtime: &Runtime<Shell>, label: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(label))
}

fn hold_save(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    executor.hold(SAVE_WORKER_TASK);
    runtime.update(|shell, _| shell.change_settings(|settings| settings.theme = Theme::Dark));
}

fn observe_close(runtime: &mut Runtime<Shell>, updater: &FakeUpdater) {
    assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
    assert_eq!(runtime.request_quit(QuitReason::User), QuitResponse::Quit);
    assert!(runtime.window_closed());
    updater.record(Event::Closed);
}

#[test]
fn hides_the_pill_while_loom_is_up_to_date() {
    let updater = Arc::new(FakeUpdater::default());
    let (runtime, _) = open_with(&updater);
    assert_eq!(updater.checks.load(Ordering::Relaxed), 1);
    assert!(runtime.presented(UPDATE_PILL_ID).is_none());
}

#[test]
fn a_failed_check_keeps_an_offered_update() {
    let updater = Arc::new(FakeUpdater::publishing());
    let (mut runtime, executor) = open_with(&updater);
    assert!(has_label(&runtime, "Update to 0.2.0"));

    updater.check_fails.store(true, Ordering::Relaxed);
    executor.advance(UPDATE_CHECK_INTERVAL);
    pump(&mut runtime, &executor);

    assert_eq!(updater.checks.load(Ordering::Relaxed), 2);
    assert!(has_label(&runtime, "Update to 0.2.0"));
}

#[test]
fn the_next_check_waits_for_the_previous_check_and_its_interval() {
    let updater = Arc::new(FakeUpdater::publishing());
    let (mut runtime, executor) = start_with(&updater);
    executor.hold(UPDATE_CHECK_TASK);
    executor.advance(UPDATE_CHECK_INTERVAL * 2);
    runtime.frame(0.0);
    assert_eq!(updater.checks.load(Ordering::Relaxed), 0);
    assert_eq!(executor.pending(), 1);

    executor.release();
    runtime.frame(0.0);
    assert_eq!(updater.checks.load(Ordering::Relaxed), 1);
    executor.advance(UPDATE_CHECK_INTERVAL.saturating_sub(BEFORE_INTERVAL));
    runtime.frame(0.0);
    assert_eq!(updater.checks.load(Ordering::Relaxed), 1);
    executor.advance(BEFORE_INTERVAL);
    pump(&mut runtime, &executor);
    assert_eq!(updater.checks.load(Ordering::Relaxed), 2);
}

#[test]
fn a_failed_download_leaves_loom_open_and_offers_retry() {
    let updater = Arc::new(FakeUpdater::publishing());
    updater.prepare_fails.store(true, Ordering::Relaxed);
    let (mut runtime, executor) = open_with(&updater);
    click(&mut runtime, UPDATE_PILL_ID);
    pump(&mut runtime, &executor);

    assert!(has_label(&runtime, "Update to 0.2.0 failed · Retry"));
    assert_eq!(runtime.take_shell_request(), None);
    assert!(!runtime.window_closed());
    updater.assert_events(&[]);

    executor.advance(UPDATE_CHECK_INTERVAL);
    runtime.frame(0.0);
    assert!(has_label(&runtime, "Update to 0.2.0 failed · Retry"));

    updater.prepare_fails.store(false, Ordering::Relaxed);
    click(&mut runtime, UPDATE_PILL_ID);
    pump(&mut runtime, &executor);
    observe_close(&mut runtime, &updater);
    assert_eq!(updater.preparations.load(Ordering::Relaxed), 2);
    updater.assert_events(&[Event::Applied(NEXT), Event::Closed]);
}

#[test]
fn checking_or_pressing_again_while_preparing_leaves_the_update_busy() {
    let updater = Arc::new(FakeUpdater::publishing());
    let (mut runtime, executor) = open_with(&updater);
    executor.hold(PREPARE_UPDATE_TASK);
    click(&mut runtime, UPDATE_PILL_ID);
    executor.advance(UPDATE_CHECK_INTERVAL);
    runtime.frame(0.0);
    assert!(has_label(&runtime, "Updating…"));

    click(&mut runtime, UPDATE_PILL_ID);
    executor.release();
    pump(&mut runtime, &executor);
    observe_close(&mut runtime, &updater);
    assert_eq!(updater.preparations.load(Ordering::Relaxed), 1);
    updater.assert_events(&[Event::Applied(NEXT), Event::Closed]);
}

#[test]
fn restarting_applies_immediately_when_there_is_nothing_to_save() {
    let updater = Arc::new(FakeUpdater::publishing());
    let (mut runtime, executor) = open_with(&updater);
    click(&mut runtime, UPDATE_PILL_ID);
    pump(&mut runtime, &executor);

    observe_close(&mut runtime, &updater);
    updater.assert_events(&[Event::Applied(NEXT), Event::Closed]);
}

#[test]
fn restarting_waits_to_save_before_applying_and_closing() {
    let updater = Arc::new(FakeUpdater::publishing());
    let (mut runtime, executor) = open_with(&updater);
    hold_save(&mut runtime, &executor);
    click(&mut runtime, UPDATE_PILL_ID);
    pump(&mut runtime, &executor);

    assert_eq!(updater.preparations.load(Ordering::Relaxed), 1);
    assert_eq!(runtime.take_shell_request(), None);
    assert!(!runtime.window_closed());
    updater.assert_events(&[]);

    executor.release();
    updater.assert_events(&[Event::Saved]);
    runtime.frame(0.0);
    observe_close(&mut runtime, &updater);
    updater.assert_events(&[Event::Saved, Event::Applied(NEXT), Event::Closed]);
}

#[test]
fn restarting_applies_once_when_save_and_timeout_complete_in_the_same_frame() {
    let updater = Arc::new(FakeUpdater::publishing());
    let (mut runtime, executor) = open_with(&updater);
    hold_save(&mut runtime, &executor);
    click(&mut runtime, UPDATE_PILL_ID);
    pump(&mut runtime, &executor);
    executor.advance(QUIT_SAVE_TIMEOUT);
    executor.release();

    runtime.frame(0.0);
    observe_close(&mut runtime, &updater);
    runtime.frame(0.0);
    assert_eq!(runtime.take_shell_request(), None);
    updater.assert_events(&[Event::Saved, Event::Applied(NEXT), Event::Closed]);
}

#[test]
fn restarting_applies_at_the_timeout_when_the_save_is_still_held() {
    let updater = Arc::new(FakeUpdater::publishing());
    let (mut runtime, executor) = open_with(&updater);
    hold_save(&mut runtime, &executor);
    click(&mut runtime, UPDATE_PILL_ID);
    pump(&mut runtime, &executor);
    executor.advance(QUIT_SAVE_TIMEOUT);

    runtime.frame(0.0);
    observe_close(&mut runtime, &updater);
    updater.assert_events(&[Event::Applied(NEXT), Event::Closed]);

    executor.release();
    runtime.frame(0.0);
    assert_eq!(runtime.take_shell_request(), None);
    updater.assert_events(&[Event::Applied(NEXT), Event::Closed, Event::Saved]);
}

#[test]
fn a_normal_close_or_quit_with_an_offered_update_never_applies_it() {
    let updater = Arc::new(FakeUpdater::publishing());
    let (mut closing, _) = open_with(&updater);
    assert_eq!(closing.request_close(), CloseResponse::Close);
    assert!(closing.window_closed());

    let (mut quitting, _) = open_with(&updater);
    assert_eq!(quitting.request_quit(QuitReason::User), QuitResponse::Quit);
    assert!(quitting.quitted());

    assert_eq!(updater.preparations.load(Ordering::Relaxed), 0);
    updater.assert_events(&[]);
}

#[test]
fn closing_before_preparation_finishes_does_not_apply_the_update() {
    let updater = Arc::new(FakeUpdater::publishing());
    let (mut runtime, executor) = open_with(&updater);
    executor.hold(PREPARE_UPDATE_TASK);
    click(&mut runtime, UPDATE_PILL_ID);

    assert_eq!(runtime.request_close(), CloseResponse::Close);
    assert!(runtime.window_closed());
    executor.release();
    pump(&mut runtime, &executor);
    assert_eq!(runtime.take_shell_request(), None);
    updater.assert_events(&[]);
}
