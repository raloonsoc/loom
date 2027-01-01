use std::io;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use loom_cache::CacheError;
use loom_domain::{MusicFolderId, OutputDeviceId, ServerId, Settings, Theme};
use rune::{Env, Runtime, Shell as RuneShell};

use super::SAVE_WORKER_TASK;
use crate::background::manual::ManualExecutor;
use crate::background::{Executor, Job, Listener};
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

#[test]
fn saves_run_strictly_in_order() -> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(RecordingStore::default());
    let (mut runtime, executor) = manual_runtime(Arc::clone(&store));
    let device = OutputDeviceId::try_from("headphones")?;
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
    Ok(())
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

    fn listen(&self, name: &'static str, listener: Listener) -> io::Result<()> {
        self.inner.listen(name, listener)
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

#[test]
fn flush_blocking_keeps_jobs_on_the_worker_and_in_order() {
    let store = Arc::new(RecordingStore::default());
    let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::default());
    let settings_store: Arc<dyn SettingsStore> = store;
    let executor: Arc<dyn Executor> = Arc::new(crate::ThreadExecutor);
    let app = app_with_executor(startup(), connector, settings_store, executor);
    let runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    let saves = runtime.state.saves.clone();

    let caller = std::thread::current().id();
    let (started_tx, started_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let order = Arc::new(Mutex::new(Vec::new()));
    let threads = Arc::new(Mutex::new(Vec::new()));

    let first_order = Arc::clone(&order);
    let first_threads = Arc::clone(&threads);
    saves.push(move || {
        first_threads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(std::thread::current().id());
        let _ = started_tx.send(());
        let _ = release_rx.recv();
        first_order
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push("old");
    });

    assert!(started_rx.recv_timeout(Duration::from_secs(2)).is_ok());
    let second_order = Arc::clone(&order);
    let second_threads = Arc::clone(&threads);
    saves.push(move || {
        second_threads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(std::thread::current().id());
        second_order
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push("new");
    });

    let releaser = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(40));
        let _ = release_tx.send(());
    });
    saves.flush_blocking(Duration::from_secs(2));
    assert!(releaser.join().is_ok());

    assert_eq!(
        *order.lock().unwrap_or_else(PoisonError::into_inner),
        ["old", "new"]
    );
    let seen = threads.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(seen.len(), 2);
    assert_ne!(seen[0], caller);
    assert_eq!(seen[0], seen[1]);
}

#[test]
fn flush_blocking_returns_at_its_deadline_when_a_job_stalls() {
    let store = Arc::new(RecordingStore::default());
    let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::default());
    let settings_store: Arc<dyn SettingsStore> = store;
    let executor: Arc<dyn Executor> = Arc::new(crate::ThreadExecutor);
    let app = app_with_executor(startup(), connector, settings_store, executor);
    let runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    let saves = runtime.state.saves.clone();

    let (started_tx, started_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    saves.push(move || {
        let _ = started_tx.send(());
        let _ = release_rx.recv();
    });
    assert!(started_rx.recv_timeout(Duration::from_secs(2)).is_ok());
    saves.push(move || {
        std::thread::sleep(Duration::from_millis(400));
    });

    let begin = std::time::Instant::now();
    saves.flush_blocking(Duration::from_millis(100));
    let elapsed = begin.elapsed();
    let _ = release_tx.send(());

    assert!(
        elapsed < Duration::from_millis(300),
        "flush_blocking took {elapsed:?}, expected ~100ms deadline"
    );
}

#[test]
fn a_push_between_jobs_does_not_start_a_second_worker() {
    let store = Arc::new(RecordingStore::default());
    let (runtime, executor) = manual_runtime(store);
    let saves = runtime.state.saves.clone();
    let nested = saves.clone();
    let idle_during_job = Arc::new(AtomicBool::new(false));
    let idle_seen = Arc::clone(&idle_during_job);
    let check_idle = saves.clone();
    saves.push(move || {
        idle_seen.store(check_idle.is_idle(), Ordering::SeqCst);
        nested.push(|| {});
    });
    assert_eq!(executor.pending(), 1);
    executor.run_pending();
    assert!(!idle_during_job.load(Ordering::SeqCst));
    assert_eq!(executor.pending(), 0);
}
