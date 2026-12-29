use std::cell::Cell;
use std::sync::Arc;

use loom_domain::{Settings, StartView, Theme, WindowMaterial};
use rune::render::unpack_fade;
use rune::{App, Cx, El, Env, Runtime, col};

use super::title_bar::{self, window_frame::WindowFrame};
use super::{INITIAL_SIZE, Shell, Startup, app, app_with_executor, app_with_view};
use crate::ServerConnector;
use crate::SettingsStore;
use crate::background::manual::ManualExecutor;
use crate::background::{Executor, ThreadExecutor};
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

fn macos_frame_view(shell: &Shell, cx: &mut Cx<Shell>) -> El {
    frame_view(shell, cx, WindowFrame::Macos)
}

fn own_controls_frame_view(shell: &Shell, cx: &mut Cx<Shell>) -> El {
    frame_view(shell, cx, WindowFrame::OwnControls)
}

fn frame_view(shell: &Shell, cx: &mut Cx<Shell>, frame: WindowFrame) -> El {
    let theme = shell.theme_for(cx);
    let scale = cx.env().scale;
    cx.foreground(theme.palette.text.into());
    col()
        .w_full()
        .h_full()
        .fill(theme.palette.page_background.into())
        .child(title_bar::render_on(
            shell,
            cx,
            &theme,
            scale,
            frame,
            crate::shell::immersive::Immersion::default(),
        ))
}

fn app_on_frame(
    frame: WindowFrame,
    startup: Startup,
    connector: Arc<dyn ServerConnector>,
    store: Arc<dyn SettingsStore>,
    executor: Arc<dyn Executor>,
) -> App<Shell> {
    let render = match frame {
        WindowFrame::Macos => macos_frame_view,
        WindowFrame::OwnControls => own_controls_frame_view,
    };
    app_with_view(startup, connector, store, executor, render)
}

pub(in crate::shell) fn runtime_on_frame(frame: WindowFrame, env: Env) -> Runtime<Shell> {
    let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::default());
    let store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
    app_on_frame(frame, startup(), connector, store, Arc::new(ThreadExecutor))
        .headless_runtime(INITIAL_SIZE, env)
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

pub(in crate::shell) fn open_library_on_frame(
    frame: WindowFrame,
    library: FakeLibrary,
    settings: Settings,
) -> Option<(Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>)> {
    let connector = Arc::new(FakeConnector::with_library(library));
    let connection: Arc<dyn ServerConnector> = Arc::clone(&connector) as Arc<dyn ServerConnector>;
    let server = saved_server().ok()?;
    let startup = Startup {
        saved_server: Some(server),
        settings,
        output_device: None,
        updater: None,
        media: None,
    };
    let store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
    let (mut runtime, executor) = manual_runtime_on_frame(frame, startup, connection, store);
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

pub(crate) fn backdrop_blur(runtime: &Runtime<Shell>, key: &str) -> f32 {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .map_or(0.0, |element| element.backdrop_blur)
}

pub(crate) fn border_color(runtime: &Runtime<Shell>, key: &str) -> Option<rune::Color> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| unreachable!("{key} is on screen"))
        .border_color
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

pub(in crate::shell) fn manual_runtime_on_frame(
    frame: WindowFrame,
    startup: Startup,
    connector: Arc<dyn ServerConnector>,
    store: Arc<dyn SettingsStore>,
) -> (Runtime<Shell>, Arc<ManualExecutor>) {
    let executor = Arc::new(ManualExecutor::new());
    let shared: Arc<dyn Executor> = Arc::clone(&executor) as Arc<dyn Executor>;
    let app = app_on_frame(frame, startup, connector, store, shared);
    (app.headless_runtime(INITIAL_SIZE, Env::default()), executor)
}

pub(crate) fn require_fixture<T>(value: Option<T>) -> T {
    let Some(value) = value else {
        unreachable!("the test setup is available");
    };
    value
}

pub(crate) fn edge_fades<S: 'static>(runtime: &Runtime<S>) -> [f32; 4] {
    runtime
        .instances
        .iter()
        .map(|instance| unpack_fade(instance.fade).0)
        .fold([0.0; 4], |widest, widths| {
            std::array::from_fn(|edge| f32::max(widest[edge], widths[edge]))
        })
}
