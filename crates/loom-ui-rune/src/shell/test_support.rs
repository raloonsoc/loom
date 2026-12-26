use std::sync::Arc;

use loom_domain::{Settings, WindowMaterial};
use rune::{App, Env, Runtime};

use super::{INITIAL_SIZE, Shell, Startup, app, app_with_executor};
use crate::ServerConnector;
use crate::SettingsStore;
use crate::background::Executor;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, MemorySettings};

pub(crate) fn startup() -> Startup {
    Startup {
        saved_server: None,
        settings: Settings::default(),
        output_device: None,
    }
}

pub(crate) fn startup_with_material(material: WindowMaterial) -> Startup {
    Startup {
        saved_server: None,
        settings: Settings {
            window_material: material,
            ..Settings::default()
        },
        output_device: None,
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

pub(crate) fn runtime_with_material(material: WindowMaterial) -> Runtime<Shell> {
    runtime_in(startup_with_material(material), Env::default())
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
