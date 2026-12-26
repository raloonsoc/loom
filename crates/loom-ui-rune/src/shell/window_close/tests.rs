use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use loom_cache::CacheError;
use loom_domain::{MusicFolderId, OutputDeviceId, ServerId, Settings, Theme};
use rune::{
    CloseResponse, Env, Key, KeyEvent, KeyPlatform, Mods, QuitReason, QuitResponse, Runtime,
    Shell as RuneShell,
};

use super::{CLOSE_TIMEOUT_TASK, Closing, QUIT_SAVE_TIMEOUT};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, MemorySettings};
use crate::shell::saves::SAVE_WORKER_TASK;
use crate::shell::test_support::{manual_app, startup};
use crate::shell::{INITIAL_SIZE, Shell, app};
use crate::{ServerConnector, SettingsStore};

const SIGNAL_DEADLINE: Duration = Duration::from_secs(1);
const JUST_BEFORE: Duration = Duration::from_millis(1);

#[derive(Default)]
struct CountingStore {
    saves: Arc<AtomicUsize>,
}

impl CountingStore {
    fn count(&self) -> usize {
        self.saves.load(Ordering::SeqCst)
    }
}

impl SettingsStore for CountingStore {
    fn save(&self, _: &Settings) -> Result<(), CacheError> {
        self.saves.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn save_output_device(&self, _: Option<&OutputDeviceId>) -> Result<(), CacheError> {
        Ok(())
    }

    fn save_music_folder(&self, _: &ServerId, _: Option<&MusicFolderId>) -> Result<(), CacheError> {
        Ok(())
    }
}

fn manual_runtime_with_store(
    store: Arc<dyn SettingsStore>,
) -> (Runtime<Shell>, Arc<ManualExecutor>) {
    let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::default());
    let (app, executor) = manual_app(startup(), connector, store);
    let mut runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    runtime.frame(0.0);
    (runtime, executor)
}

fn manual_runtime(store: Arc<CountingStore>) -> (Runtime<Shell>, Arc<ManualExecutor>) {
    let settings_store: Arc<dyn SettingsStore> = store;
    manual_runtime_with_store(settings_store)
}

fn queue_change(runtime: &mut Runtime<Shell>) {
    runtime.update(|shell, _| shell.change_settings(|settings| settings.theme = Theme::Dark));
}

fn quit_shortcut(runtime: &mut Runtime<Shell>) {
    runtime.set_key_platform(KeyPlatform::Mac);
    runtime.key(KeyEvent {
        key: Key::Command('q'),
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
    });
    runtime.frame(0.0);
}

#[test]
fn closing_with_nothing_to_save_closes_at_once() {
    let store = Arc::new(CountingStore::default());
    let (mut runtime, _executor) = manual_runtime(Arc::clone(&store));
    assert_eq!(runtime.request_close(), CloseResponse::Close);
    assert!(runtime.window_closed());
    assert_eq!(store.count(), 0);
}

#[test]
fn closing_during_a_slow_save_is_deferred_until_it_finishes() {
    let store = Arc::new(CountingStore::default());
    let (mut runtime, executor) = manual_runtime(Arc::clone(&store));
    queue_change(&mut runtime);
    assert_eq!(runtime.request_close(), CloseResponse::Defer);
    assert!(!runtime.window_closed());
    assert_eq!(runtime.request_close(), CloseResponse::Defer);
    assert!(!runtime.window_closed());
    assert_eq!(runtime.state.closing, Closing::Saving);
    assert_eq!(store.count(), 0);
    runtime.frame(0.0);
    assert_eq!(runtime.take_shell_request(), None);
    assert_eq!(runtime.state.closing, Closing::Saving);

    executor.run_pending();
    assert_eq!(store.count(), 1);
    assert_eq!(runtime.take_shell_request(), None);
    runtime.frame(0.0);
    assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
    assert_eq!(runtime.state.closing, Closing::Closed);
    executor.advance(QUIT_SAVE_TIMEOUT);
    runtime.frame(0.0);
    assert_eq!(runtime.take_shell_request(), None);
}

#[test]
fn a_save_that_never_ends_quits_on_the_timeout() {
    let store = Arc::new(CountingStore::default());
    let (mut runtime, executor) = manual_runtime(Arc::clone(&store));
    executor.hold(SAVE_WORKER_TASK);
    queue_change(&mut runtime);
    assert_eq!(runtime.request_close(), CloseResponse::Defer);
    assert_eq!(runtime.state.closing, Closing::Saving);
    executor.advance(QUIT_SAVE_TIMEOUT.saturating_sub(JUST_BEFORE));
    runtime.frame(0.0);
    assert_eq!(runtime.take_shell_request(), None);
    assert_eq!(runtime.state.closing, Closing::Saving);

    executor.advance(JUST_BEFORE);
    assert_eq!(runtime.take_shell_request(), None);
    runtime.frame(0.0);
    assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
    assert_eq!(runtime.state.closing, Closing::Closed);
    assert_eq!(store.count(), 0);
}

#[test]
fn quit_request_goes_through_the_same_save_guard() {
    let store = Arc::new(CountingStore::default());
    let (mut idle, _idle_executor) = manual_runtime(Arc::clone(&store));
    assert_eq!(idle.request_quit(QuitReason::User), QuitResponse::Quit);
    assert!(idle.quitted());

    let (mut saving, executor) = manual_runtime(Arc::clone(&store));
    queue_change(&mut saving);
    assert_eq!(saving.request_quit(QuitReason::User), QuitResponse::Defer);
    assert!(!saving.quitted());
    assert_eq!(saving.state.closing, Closing::Saving);
    assert_eq!(saving.request_close(), CloseResponse::Defer);
    assert_eq!(store.count(), 0);
    saving.frame(0.0);
    assert_eq!(saving.take_shell_request(), None);

    executor.run_pending();
    saving.frame(0.0);
    assert_eq!(saving.take_shell_request(), Some(RuneShell::Quit));
    assert_eq!(saving.state.closing, Closing::Closed);
}

#[test]
fn ending_the_session_accepts_quit_and_saves_synchronously() {
    let store = Arc::new(CountingStore::default());
    let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::default());
    let settings_store: Arc<dyn SettingsStore> = store.clone();
    let executor: Arc<dyn crate::Executor> = Arc::new(crate::ThreadExecutor);
    let app = crate::shell::app_with_executor(startup(), connector, settings_store, executor);
    let mut runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    runtime.frame(0.0);
    queue_change(&mut runtime);

    assert_eq!(
        runtime.request_quit(QuitReason::SessionEnd),
        QuitResponse::Quit
    );
    assert!(runtime.quitted());
    assert_eq!(store.count(), 1);
}

#[test]
fn a_cancelled_end_session_keeps_saving_on_a_later_quit() {
    let store = Arc::new(CountingStore::default());
    let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::default());
    let settings_store: Arc<dyn SettingsStore> = store.clone();
    let executor: Arc<dyn crate::Executor> = Arc::new(crate::ThreadExecutor);
    let app = crate::shell::app_with_executor(startup(), connector, settings_store, executor);
    let mut runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    runtime.frame(0.0);

    queue_change(&mut runtime);
    runtime.update(super::on_quit);
    assert_eq!(store.count(), 1);
    assert_eq!(runtime.state.closing, Closing::Open);

    runtime.update(|shell, _| shell.change_settings(|settings| settings.theme = Theme::Light));
    runtime.update(super::on_quit);
    assert_eq!(store.count(), 2);
    assert_eq!(runtime.state.closing, Closing::Open);
}

#[test]
fn ending_the_session_supersedes_a_deferred_interactive_quit() {
    struct DelayedStore {
        saves: Arc<AtomicUsize>,
    }
    impl SettingsStore for DelayedStore {
        fn save(&self, _: &Settings) -> Result<(), CacheError> {
            std::thread::sleep(Duration::from_millis(40));
            self.saves.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
        fn save_output_device(&self, _: Option<&OutputDeviceId>) -> Result<(), CacheError> {
            Ok(())
        }
        fn save_music_folder(
            &self,
            _: &ServerId,
            _: Option<&MusicFolderId>,
        ) -> Result<(), CacheError> {
            Ok(())
        }
    }
    let saves = Arc::new(AtomicUsize::new(0));
    let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::default());
    let settings_store: Arc<dyn SettingsStore> = Arc::new(DelayedStore {
        saves: Arc::clone(&saves),
    });
    let executor: Arc<dyn crate::Executor> = Arc::new(crate::ThreadExecutor);
    let app = crate::shell::app_with_executor(startup(), connector, settings_store, executor);
    let mut runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    runtime.frame(0.0);
    queue_change(&mut runtime);
    assert_eq!(runtime.request_quit(QuitReason::User), QuitResponse::Defer);

    assert_eq!(
        runtime.request_quit(QuitReason::SessionEnd),
        QuitResponse::Quit
    );
    assert!(runtime.quitted());
    assert!(runtime.state.close_timeout.is_none());
    assert_eq!(saves.load(Ordering::SeqCst), 1);
}

#[test]
fn a_save_finishing_after_the_timeout_does_not_finish_twice() {
    let store = Arc::new(CountingStore::default());
    let (mut runtime, executor) = manual_runtime(Arc::clone(&store));
    executor.hold(SAVE_WORKER_TASK);
    queue_change(&mut runtime);
    assert_eq!(runtime.request_close(), CloseResponse::Defer);
    executor.advance(QUIT_SAVE_TIMEOUT);
    runtime.frame(0.0);
    assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
    assert_eq!(runtime.state.closing, Closing::Closed);

    executor.release();
    assert_eq!(store.count(), 1);
    runtime.frame(0.0);
    assert_eq!(runtime.take_shell_request(), None);
    assert_eq!(runtime.state.closing, Closing::Closed);
}

#[test]
fn a_save_still_waiting_outlives_the_shell() {
    let store = Arc::new(CountingStore::default());
    let (mut runtime, executor) = manual_runtime(Arc::clone(&store));
    executor.hold(SAVE_WORKER_TASK);
    queue_change(&mut runtime);
    assert_eq!(runtime.request_close(), CloseResponse::Defer);
    drop(runtime);
    executor.release();
    assert_eq!(store.count(), 1);
}

#[test]
fn the_quit_shortcut_goes_through_the_same_save_guard() {
    let store = Arc::new(CountingStore::default());
    let (mut idle, _idle_executor) = manual_runtime(Arc::clone(&store));
    idle.frame(0.0);
    quit_shortcut(&mut idle);
    assert_eq!(idle.take_shell_request(), Some(RuneShell::Quit));

    let (mut saving, executor) = manual_runtime(Arc::clone(&store));
    queue_change(&mut saving);
    quit_shortcut(&mut saving);
    assert_eq!(saving.state.closing, Closing::Saving);
    assert_eq!(saving.take_shell_request(), None);

    executor.run_pending();
    saving.frame(0.0);
    assert_eq!(store.count(), 1);
    assert_eq!(saving.take_shell_request(), Some(RuneShell::Quit));
}

#[test]
fn a_save_ending_together_with_the_timeout_quits_once() {
    let store = Arc::new(CountingStore::default());
    let (mut runtime, executor) = manual_runtime(Arc::clone(&store));
    queue_change(&mut runtime);
    assert_eq!(runtime.request_close(), CloseResponse::Defer);
    executor.advance(QUIT_SAVE_TIMEOUT);
    runtime.frame(0.0);
    assert_eq!(store.count(), 1);
    assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
    runtime.frame(0.0);
    assert_eq!(runtime.take_shell_request(), None);
}

#[test]
fn a_save_still_runs_when_its_timeout_cannot_start() {
    let store = Arc::new(CountingStore::default());
    let (mut runtime, executor) = manual_runtime(Arc::clone(&store));
    executor.refuse(CLOSE_TIMEOUT_TASK);
    queue_change(&mut runtime);
    assert_eq!(runtime.request_close(), CloseResponse::Defer);
    executor.run_pending();
    runtime.frame(0.0);
    assert_eq!(store.count(), 1);
    assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
}

#[test]
fn the_window_waits_for_the_timeout_when_the_save_worker_cannot_start() {
    let store = Arc::new(CountingStore::default());
    let (mut runtime, executor) = manual_runtime(Arc::clone(&store));
    executor.refuse(SAVE_WORKER_TASK);
    queue_change(&mut runtime);
    assert_eq!(executor.pending(), 0);
    assert_eq!(runtime.request_close(), CloseResponse::Defer);
    assert!(!runtime.window_closed());
    assert_eq!(runtime.state.closing, Closing::Saving);
    executor.advance(QUIT_SAVE_TIMEOUT);
    runtime.frame(0.0);
    assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
    assert_eq!(runtime.state.closing, Closing::Closed);
    assert!(!runtime.state.saves.is_idle());
    assert_eq!(store.count(), 0);
}

#[test]
fn the_window_closes_when_neither_the_save_nor_its_timeout_can_start() {
    let store = Arc::new(CountingStore::default());
    let (mut runtime, executor) = manual_runtime(Arc::clone(&store));
    executor.refuse(SAVE_WORKER_TASK);
    executor.refuse(CLOSE_TIMEOUT_TASK);
    queue_change(&mut runtime);
    assert_eq!(runtime.request_close(), CloseResponse::Close);
    assert_eq!(runtime.state.closing, Closing::Closed);
}

#[test]
fn a_setting_changed_just_before_closing_is_saved() {
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor) = manual_runtime_with_store(store.clone());
    queue_change(&mut runtime);
    assert_eq!(runtime.request_close(), CloseResponse::Defer);
    assert!(!runtime.window_closed());
    executor.run_pending();
    runtime.frame(0.0);
    assert_eq!(
        store.saved().map(|settings| settings.theme),
        Some(Theme::Dark)
    );
    assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
}

struct BlockingStore {
    thread: Mutex<Option<ThreadId>>,
    started: Mutex<Sender<()>>,
    release: Mutex<mpsc::Receiver<()>>,
    finished: Mutex<Sender<()>>,
}

impl SettingsStore for BlockingStore {
    fn save(&self, _: &Settings) -> Result<(), CacheError> {
        *self.thread.lock().unwrap_or_else(PoisonError::into_inner) =
            Some(std::thread::current().id());
        self.started
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .send(())
            .unwrap_or(());
        self.release
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .recv()
            .unwrap_or(());
        self.finished
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .send(())
            .unwrap_or(());
        Ok(())
    }

    fn save_output_device(&self, _: Option<&OutputDeviceId>) -> Result<(), CacheError> {
        Ok(())
    }

    fn save_music_folder(&self, _: &ServerId, _: Option<&MusicFolderId>) -> Result<(), CacheError> {
        Ok(())
    }
}

#[test]
fn the_save_worker_runs_off_the_calling_thread() {
    let caller = std::thread::current().id();
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (finished_tx, finished_rx) = mpsc::channel();
    let store = Arc::new(BlockingStore {
        thread: Mutex::new(None),
        started: Mutex::new(started_tx),
        release: Mutex::new(release_rx),
        finished: Mutex::new(finished_tx),
    });
    let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::default());
    let settings_store: Arc<dyn SettingsStore> = store.clone();
    let mut runtime =
        app(startup(), connector, settings_store).headless_runtime(INITIAL_SIZE, Env::default());
    runtime.frame(0.0);
    queue_change(&mut runtime);
    assert!(
        started_rx.recv_timeout(SIGNAL_DEADLINE).is_ok(),
        "the save starts on the worker"
    );
    let worker = *store.thread.lock().unwrap_or_else(PoisonError::into_inner);
    assert_ne!(worker, Some(caller));
    assert_eq!(runtime.request_close(), CloseResponse::Defer);
    assert_eq!(runtime.state.closing, Closing::Saving);

    assert!(release_tx.send(()).is_ok());
    assert!(finished_rx.recv_timeout(SIGNAL_DEADLINE).is_ok());
    let until = Instant::now() + SIGNAL_DEADLINE;
    let mut request = None;
    while Instant::now() < until {
        runtime.frame(0.0);
        if let Some(taken) = runtime.take_shell_request() {
            request = Some(taken);
            break;
        }
        std::thread::yield_now();
    }
    assert_eq!(request, Some(RuneShell::Quit));
    assert_eq!(runtime.state.closing, Closing::Closed);
}
