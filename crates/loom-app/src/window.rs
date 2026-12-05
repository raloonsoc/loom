use gpui_kit::{
    App, AppContext, QuitMode, TitlebarOptions, WindowBounds, WindowOptions, application, init,
    open_window, px, size,
};
use loom_ui::{AppAssets, AppShell, register_fonts};

const WINDOW_TITLE: &str = "Loom";
const INITIAL_WIDTH: f32 = 1280.0;
const INITIAL_HEIGHT: f32 = 800.0;

pub(crate) fn run() {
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
            if let Err(error) = open_app_shell(cx) {
                tracing::error!(%error, "could not open the main window");
                cx.quit();
            }
        });
}

fn open_app_shell(cx: &mut App) -> gpui_kit::Result<()> {
    let window_bounds =
        WindowBounds::centered(None, size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT)), cx);

    open_window(
        WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some(WINDOW_TITLE.into()),
                ..Default::default()
            }),
            window_bounds: Some(window_bounds),
            is_resizable: true,
            ..Default::default()
        },
        cx,
        |_window, cx| cx.new(|_cx| AppShell::new()),
    )?;

    tracing::info!("main window opened");
    Ok(())
}
