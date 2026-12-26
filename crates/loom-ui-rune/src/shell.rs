use std::sync::Arc;

use loom_domain::WindowMaterial;
use rune::raw_window_handle::WindowHandle as RawWindowHandle;
use rune::{App, AppSpec, CloseResponse, Cx, El, Tx, WindowHandle, col};
use thiserror::Error;

use crate::app_menu::settings_item;
use crate::background::{Background, Executor, Task, ThreadExecutor};
use crate::keymap::{APP_SHELL_CONTEXT, Quit, keymap};
use crate::theme::{DARK, FONT_FAMILIES, FONTS, LIGHT};
use crate::window_material;
use window_close::Closing;

#[cfg(test)]
mod captures;
mod title_bar;
mod window_close;

const APP_NAME: &str = "Loom";
pub(crate) const INITIAL_SIZE: (f32, f32) = (1280.0, 800.0);
const SHELL_KEY: &str = "app-shell";

pub type SaveJob = Box<dyn FnOnce() + Send>;

#[derive(Debug, PartialEq, Eq, Error)]
pub enum NativeWindowError {
    #[error("window is not open")]
    NotOpen,
    #[error("window handle unavailable: {0}")]
    HandleUnavailable(String),
}

pub struct Shell {
    background: Background<Shell>,
    window: Option<WindowHandle>,
    pub material: WindowMaterial,
    closing: Closing,
    save: Option<SaveJob>,
    close_timeout: Option<Task>,
}

#[must_use]
pub fn app(material: WindowMaterial, save: Option<SaveJob>) -> App<Shell> {
    app_with_executor(material, save, Arc::new(ThreadExecutor))
}

#[must_use]
pub(crate) fn app_with_executor(
    material: WindowMaterial,
    save: Option<SaveJob>,
    executor: Arc<dyn Executor>,
) -> App<Shell> {
    let app = App::new(AppSpec {
        #[cfg(test)]
        scenes: captures::SCENES,
        fonts: FONTS,
        families: FONT_FAMILIES,
        ..AppSpec::without_init(APP_NAME, INITIAL_SIZE, view)
    });
    let handle = app.handle();
    let window_handle = app.handle();
    let released_handle = app.handle();
    app.init(move || Shell {
        background: Background::new(handle, executor),
        window: None,
        material,
        closing: Closing::Open,
        save,
        close_timeout: None,
    })
    .srgb_blend(true)
    .centered()
    .transparent(window_material::transparent(material))
    .window_backdrop(window_material::backdrop(material))
    .titlebar(title_bar::titlebar())
    .on_window(move |window| {
        let window = window.clone();
        window_handle.update(move |shell, _| shell.window = Some(window));
    })
    .on_window_released(move |_| released_handle.update(|shell, _| shell.window = None))
    .on_close_request(window_close::on_close_request)
    .on_quit_request(window_close::on_quit_request)
    .menu_item(settings_item())
    .keymap(keymap())
}

impl Shell {
    pub fn set_material(&mut self, material: WindowMaterial, tx: &mut Tx) {
        self.material = material;
        window_material::apply(material, tx);
    }

    /// # Errors
    ///
    /// Returns an error when the native window is not open or its raw handle is unavailable.
    pub fn with_native_window<R>(
        &self,
        f: impl for<'a> FnOnce(RawWindowHandle<'a>) -> R,
    ) -> Result<R, NativeWindowError> {
        let Some(window) = &self.window else {
            return Err(NativeWindowError::NotOpen);
        };
        window
            .with_raw_handle(f)
            .map_err(NativeWindowError::HandleUnavailable)
    }
}

fn view(shell: &Shell, cx: &mut Cx<Shell>) -> El {
    let mut root = col()
        .key(SHELL_KEY)
        .key_context(APP_SHELL_CONTEXT)
        .w_full()
        .h_full()
        .on_action::<Shell, Quit>(on_quit);
    if let Some(layer) = window_material::layer(shell.material) {
        root = root.child(layer);
    }
    let title_bar = title_bar::render(cx);
    if shell.material == WindowMaterial::Opaque {
        let palette = if cx.system_dark() { DARK } else { LIGHT };
        return root
            .fill(palette.page_background.into())
            .child(title_bar.fill(palette.surface.into()));
    }
    root.child(title_bar)
}

fn on_quit(shell: &mut Shell, tx: &mut Tx) -> bool {
    if shell.close_requested() == CloseResponse::Close {
        tx.quit();
    }
    true
}

#[cfg(test)]
mod tests {
    use loom_domain::WindowMaterial;
    use rune::Env;

    use super::{INITIAL_SIZE, NativeWindowError, SHELL_KEY, app};

    #[test]
    fn the_shell_fills_the_window() {
        let mut runtime =
            app(WindowMaterial::Opaque, None).headless_runtime(INITIAL_SIZE, Env::default());
        runtime.frame(0.0);
        assert_eq!(
            runtime.presented(SHELL_KEY).map(|(rect, _)| rect),
            Some([0.0, 0.0, INITIAL_SIZE.0, INITIAL_SIZE.1]),
        );
    }

    #[test]
    fn native_window_access_is_unavailable_before_the_window_opens() {
        let mut runtime =
            app(WindowMaterial::Opaque, None).headless_runtime(INITIAL_SIZE, Env::default());
        runtime.frame(0.0);
        assert!(matches!(
            runtime.state.with_native_window(|_| ()),
            Err(NativeWindowError::NotOpen)
        ));
    }
}
