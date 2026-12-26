use std::io;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use loom_cache::CacheError;
use loom_domain::{MusicFolderId, OutputDeviceId, ServerId, Settings, Theme};
use rune::{Env, Runtime, Shell as RuneShell};

use super::SAVE_WORKER_TASK;
use crate::background::manual::ManualExecutor;
use crate::background::{Executor, Job};
use crate::fixtures::FakeConnector;
use crate::shell::test_support::startup;
use crate::shell::{INITIAL_SIZE, Shell, app_with_executor};
use crate::{ServerConnector, SettingsStore};

#[derive(Default)]
struct RecordingStore {
    events: Arc<Mutex<Vec<String>>>,
}

impl RecordingStore {
    fn events(&self) -> Vec<String> {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl SettingsStore for RecordingStore {
    fn save(&self, settings: &Settings) -> Result<(), CacheError> {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(format!("settings:{:?}", settings.theme));
        Ok(())
    }

    fn save_output_device(&self, device: Option<&OutputDeviceId>) -> Result<(), CacheError> {
        let label = device.map_or_else(|| "default".to_owned(), ToString::to_string);
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(format!("output:{label}"));
        Ok(())
    }

    fn save_music_folder(&self, _: &ServerId, _: Option<&MusicFolderId>) -> Result<(), CacheError> {
        Ok(())
    }
}

fn manual_runtime(store: Arc<RecordingStore>) -> (Runtime<Shell>, Arc<ManualExecutor>) {
    let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::default());
    let settings_store: Arc<dyn SettingsStore> = store;
    let executor = Arc::new(ManualExecutor::new());
    let shared: Arc<dyn Executor> = executor.clone();
    let app = app_with_executor(startup(), connector, settings_store, shared);
    let mut runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    runtime.frame(0.0);
    (runtime, executor)
}

fn device() -> Option<OutputDeviceId> {
    OutputDeviceId::try_from("headphones").ok()
}

#[test]
fn saves_run_strictly_in_order() {
    let store = Arc::new(RecordingStore::default());
    let (mut runtime, executor) = manual_runtime(Arc::clone(&store));
    let Some(device) = device() else {
        return;
    };
    runtime.update(|shell, _| shell.change_settings(|settings| settings.theme = Theme::Light));
    runtime.update(|shell, _| shell.remember_output_device(Some(device.clone())));
    runtime.update(|shell, _| shell.change_settings(|settings| settings.theme = Theme::Dark));
    assert_eq!(runtime.state.output_device, Some(device));
    assert_eq!(executor.pending(), 1);
    executor.run_pending();
    runtime.frame(0.0);
    assert_eq!(
        store.events(),
        [
            "settings:Light".to_owned(),
            "output:headphones".to_owned(),
            "settings:Dark".to_owned()
        ]
    );
}

#[test]
fn a_save_job_can_queue_another_save_while_running() {
    let store = Arc::new(RecordingStore::default());
    let (runtime, executor) = manual_runtime(store);
    let order = Arc::new(Mutex::new(Vec::new()));
    let saves = runtime.state.saves.clone();
    let nested = saves.clone();
    let first = Arc::clone(&order);
    let second = Arc::clone(&order);
    saves.push(move || {
        first.lock().unwrap_or_else(PoisonError::into_inner).push(1);
        nested.push(move || {
            second
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(2);
        });
    });
    executor.run_pending();
    assert_eq!(
        *order.lock().unwrap_or_else(PoisonError::into_inner),
        [1, 2]
    );
}

#[test]
fn queued_saves_finish_after_the_shell_is_dropped() {
    let store = Arc::new(RecordingStore::default());
    let (runtime, executor) = manual_runtime(store);
    executor.hold(SAVE_WORKER_TASK);
    let count = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&count);
    runtime.state.saves.push(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    });
    assert_eq!(executor.pending(), 1);
    drop(runtime);
    executor.release();
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

struct FlakyExecutor {
    inner: ManualExecutor,
    failed: AtomicBool,
}

impl FlakyExecutor {
    fn new() -> Self {
        Self {
            inner: ManualExecutor::new(),
            failed: AtomicBool::new(false),
        }
    }
}

impl Executor for FlakyExecutor {
    fn run_after(&self, name: &'static str, delay: Duration, job: Job) -> io::Result<()> {
        if name == SAVE_WORKER_TASK && !self.failed.swap(true, Ordering::SeqCst) {
            return Err(io::Error::other("the save worker is unavailable"));
        }
        Executor::run_after(&self.inner, name, delay, job)
    }
}

fn flaky_runtime(store: Arc<RecordingStore>) -> (Runtime<Shell>, Arc<FlakyExecutor>) {
    let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::default());
    let settings_store: Arc<dyn SettingsStore> = store;
    let executor = Arc::new(FlakyExecutor::new());
    let shared: Arc<dyn Executor> = executor.clone();
    let app = app_with_executor(startup(), connector, settings_store, shared);
    let mut runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    runtime.frame(0.0);
    (runtime, executor)
}

#[test]
fn a_worker_that_cannot_start_keeps_its_jobs_and_retries_on_the_next_push() {
    let store = Arc::new(RecordingStore::default());
    let (mut runtime, executor) = flaky_runtime(Arc::clone(&store));
    runtime.update(|shell, _| shell.change_settings(|settings| settings.theme = Theme::Light));
    assert_eq!(executor.inner.pending(), 0);
    runtime.update(|shell, _| shell.change_settings(|settings| settings.theme = Theme::Dark));
    assert_eq!(executor.inner.pending(), 1);
    executor.inner.run_pending();
    runtime.frame(0.0);
    assert_eq!(
        store.events(),
        ["settings:Light".to_owned(), "settings:Dark".to_owned()]
    );
}

#[test]
fn a_worker_that_cannot_start_keeps_its_jobs_and_retries_on_close() {
    let store = Arc::new(RecordingStore::default());
    let (mut runtime, executor) = flaky_runtime(Arc::clone(&store));
    runtime.update(|shell, _| shell.change_settings(|settings| settings.theme = Theme::Light));
    assert_eq!(executor.inner.pending(), 0);
    assert_eq!(runtime.request_close(), rune::CloseResponse::Defer);
    assert_eq!(executor.inner.pending(), 2);
    executor.inner.run_pending();
    runtime.frame(0.0);
    assert_eq!(store.events(), ["settings:Light".to_owned()]);
    assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
}
