use gpui_kit::{
    App, AppContext, QuitMode, Window, WindowBounds, WindowOptions, application, init, open_window,
    px, size,
};
use std::sync::Arc;

use loom_cache::CoverArtStore;
use loom_os::{MediaSession, request_channel};
use loom_ui::{
    AppAssets, AppShell, ServerConnector, SettingsStore, Startup, SystemMedia, Updater, bind_keys,
    register_fonts, set_app_menus, shell_window_options,
};
use loom_update::{AppVersion, SelfUpdate};
use raw_window_handle::HasWindowHandle;

use crate::storage::Storage;

const INITIAL_WIDTH: f32 = 1280.0;
const INITIAL_HEIGHT: f32 = 800.0;

pub(crate) fn run(storage: Storage) {
    application()
        .with_assets(AppAssets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx| {
            init(cx);
            if let Err(error) = register_fonts(cx) {
                tracing::error!(%error, "could not register the UI fonts");
                cx.quit();
                return;
            }
            if let Err(error) = bind_keys(cx) {
                tracing::error!(%error, "could not register the keyboard shortcuts");
                cx.quit();
                return;
            }
            set_app_menus(cx);
            if let Err(error) = open_app_shell(storage, cx) {
                tracing::error!(%error, "could not open the main window");
                cx.quit();
            }
        });
}

fn open_app_shell(storage: Storage, cx: &mut App) -> gpui_kit::Result<()> {
    let Storage {
        connector,
        database,
        saved_server,
        settings,
        output_device,
        artwork,
    } = storage;
    let connector: Arc<dyn ServerConnector> = Arc::new(connector);
    let settings_store: Arc<dyn SettingsStore> = database;
    let startup = Startup {
        saved_server,
        settings,
        output_device,
    };
    let updater = self_update();
    let window_bounds =
        WindowBounds::centered(None, size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT)), cx);

    open_window(
        WindowOptions {
            window_bounds: Some(window_bounds),
            is_resizable: true,
            ..shell_window_options(&startup.settings)
        },
        cx,
        |window, cx| {
            let media = system_media(window, artwork);
            cx.new(|cx| {
                AppShell::new(
                    connector,
                    settings_store,
                    startup,
                    media,
                    updater,
                    window,
                    cx,
                )
            })
        },
    )?;

    tracing::info!("main window opened");
    Ok(())
}

fn system_media(window: &Window, artwork: Arc<CoverArtStore>) -> SystemMedia {
    let (sender, requests) = request_channel();
    let session = match HasWindowHandle::window_handle(window) {
        Ok(handle) => MediaSession::new(handle.as_raw(), sender),
        Err(error) => {
            tracing::warn!(%error, "the window handle is unavailable for the system media controls");
            MediaSession::disabled()
        }
    };
    SystemMedia {
        session: Box::new(session),
        requests,
        artwork,
    }
}

fn self_update() -> Option<Arc<dyn Updater>> {
    if cfg!(debug_assertions) {
        tracing::debug!("update checks are off in debug builds");
        return None;
    }
    let current = match env!("CARGO_PKG_VERSION").parse::<AppVersion>() {
        Ok(current) => current,
        Err(error) => {
            tracing::warn!(%error, "update checks are off");
            return None;
        }
    };
    let executable = match std::env::current_exe() {
        Ok(executable) => executable,
        Err(error) => {
            tracing::warn!(%error, "update checks are off: the running executable is unknown");
            return None;
        }
    };
    match SelfUpdate::new(current, &executable) {
        Ok(updater) => Some(Arc::new(updater)),
        Err(error) => {
            tracing::info!(%error, "update checks are off");
            None
        }
    }
}
