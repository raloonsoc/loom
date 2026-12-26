use std::cell::Cell;
use std::sync::Arc;

use loom_domain::{Settings, StartView, Theme, WindowMaterial};
use rune::{App, Env, Runtime};

use super::{INITIAL_SIZE, Shell, Startup, app, app_with_executor};
use crate::ServerConnector;
use crate::SettingsStore;
use crate::background::Executor;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, MemorySettings, saved_server};

thread_local! {
    static VIEW_RENDERS: Cell<usize> = const { Cell::new(0) };
}

pub(crate) fn record_view() {
    VIEW_RENDERS.with(|renders| renders.set(renders.get() + 1));
}

pub(crate) fn view_renders() -> usize {
    VIEW_RENDERS.with(Cell::get)
}

pub(crate) fn reset_view_renders() {
    VIEW_RENDERS.with(|renders| renders.set(0));
}

pub(crate) fn startup() -> Startup {
    Startup {
        saved_server: None,
        settings: Settings::default(),
        output_device: None,
        updater: None,
        media: None,
    }
}

pub(crate) fn runtime_in(startup: Startup, env: Env) -> Runtime<Shell> {
    let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::default());
    let store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
    app(startup, connector, store).headless_runtime(INITIAL_SIZE, env)
}

pub(crate) fn runtime() -> Runtime<Shell> {
    runtime_in(startup(), Env::default())
}

pub(crate) fn library_runtime(
    connector: Arc<dyn ServerConnector>,
    settings: Settings,
) -> Option<(Runtime<Shell>, Arc<ManualExecutor>)> {
    let server = saved_server().ok()?;
    let startup = Startup {
        saved_server: Some(server),
        settings,
        output_device: None,
        updater: None,
        media: None,
    };
    let store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
    Some(manual_runtime(startup, connector, store))
}

pub(crate) fn pump(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    const ROUNDS: usize = 8;
    for _ in 0..ROUNDS {
        executor.run_pending();
        runtime.frame(0.0);
    }
}

pub(crate) fn open_library(
    library: FakeLibrary,
    settings: Settings,
) -> Option<(Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>)> {
    let connector = Arc::new(FakeConnector::with_library(library));
    let connection: Arc<dyn ServerConnector> = Arc::clone(&connector) as Arc<dyn ServerConnector>;
    let (mut runtime, executor) = library_runtime(connection, settings)?;
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    Some((runtime, executor, connector))
}

pub(crate) fn albums_settings() -> Settings {
    Settings {
        start_view: StartView::Albums,
        theme: Theme::Light,
        window_material: WindowMaterial::Opaque,
        ..Settings::default()
    }
}

pub(crate) fn open_album_page(
    library: FakeLibrary,
    album: &str,
) -> Option<(Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>)> {
    let (mut runtime, executor, connector) = open_library(library, albums_settings())?;
    click(&mut runtime, album);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    Some((runtime, executor, connector))
}

pub(crate) fn click(runtime: &mut Runtime<Shell>, key: &str) {
    assert!(runtime.try_click(key).is_ok(), "{key} is clickable");
    runtime.frame(0.0);
}

pub(crate) fn settle(runtime: &mut Runtime<Shell>) {
    runtime.settle_all();
    runtime.frame(0.0);
}

pub(crate) fn manual_app(
    startup: Startup,
    connector: Arc<dyn ServerConnector>,
    store: Arc<dyn SettingsStore>,
) -> (App<Shell>, Arc<ManualExecutor>) {
    let executor = Arc::new(ManualExecutor::new());
    let shared: Arc<dyn Executor> = executor.clone();
    (
        app_with_executor(startup, connector, store, shared),
        executor,
    )
}

pub(crate) fn manual_runtime(
    startup: Startup,
    connector: Arc<dyn ServerConnector>,
    store: Arc<dyn SettingsStore>,
) -> (Runtime<Shell>, Arc<ManualExecutor>) {
    let (app, executor) = manual_app(startup, connector, store);
    (app.headless_runtime(INITIAL_SIZE, Env::default()), executor)
}

pub(crate) fn require_fixture<T>(value: Option<T>) -> T {
    let Some(value) = value else {
        unreachable!("the test setup is available");
    };
    value
}
