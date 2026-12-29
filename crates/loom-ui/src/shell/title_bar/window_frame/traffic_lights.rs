use rune::{CloseResponse, Color, Cx, El, TextStyle, Tx, el, row, text};

use crate::Palette;
use crate::shell::Shell;
use crate::visual::outline_hovered;

const LIGHT_SIZE: f32 = 12.0;
const LIGHT_RADIUS: f32 = LIGHT_SIZE / 2.0;
const LIGHT_GAP: f32 = 8.0;
const LIGHT_BORDER: f32 = 1.0;
const GLYPH_SIZE: f32 = 10.0;
const GLYPH_WEIGHT: f32 = 400.0;
const GLYPH_STYLE: TextStyle = TextStyle::new(GLYPH_SIZE, GLYPH_WEIGHT).lh(LIGHT_SIZE);
const GLYPH_HIDDEN: f32 = 0.0;
const GLYPH_VISIBLE: f32 = 1.0;
const CLOSE_COLOR: u32 = 0x00ff_5f57;
const MINIMIZE_COLOR: u32 = 0x00fe_bc2e;
const MAXIMIZE_COLOR: u32 = 0x0028_c840;
const INACTIVE_COLOR: u32 = 0x9999_9966;
const BORDER_COLOR: u32 = 0x0000_001f;
const GLYPH_COLOR: u32 = 0x0000_0099;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowButton {
    Minimize,
    Maximize,
    Close,
}

impl WindowButton {
    const ALL: [Self; 3] = [Self::Minimize, Self::Maximize, Self::Close];

    const fn id(self) -> &'static str {
        match self {
            Self::Minimize => "window-minimize",
            Self::Maximize => "window-maximize",
            Self::Close => "window-close",
        }
    }

    const fn glyph(self) -> &'static str {
        match self {
            Self::Minimize => "−",
            Self::Maximize => "+",
            Self::Close => "×",
        }
    }

    fn color(self) -> Color {
        Color::srgb(match self {
            Self::Minimize => MINIMIZE_COLOR,
            Self::Maximize => MAXIMIZE_COLOR,
            Self::Close => CLOSE_COLOR,
        })
    }
}

pub(super) fn render(palette: &Palette, cx: &Cx<Shell>) -> El {
    let active = cx.window_focused();
    row().hover_group().items_center().gap(LIGHT_GAP).children(
        WindowButton::ALL
            .map(|button| light(button, &LightColors::new(button, active, palette), palette)),
    )
}

struct LightColors {
    fill: Color,
    border: Color,
    glyph: Color,
    resting_glyph: f32,
}

impl LightColors {
    fn new(button: WindowButton, active: bool, palette: &Palette) -> Self {
        if let Some(theme) = palette.contrast.theme() {
            return Self {
                fill: theme.window.into(),
                border: theme.text.into(),
                glyph: theme.text.into(),
                resting_glyph: GLYPH_VISIBLE,
            };
        }
        Self {
            fill: if active {
                button.color()
            } else {
                Color::srgba(INACTIVE_COLOR)
            },
            border: Color::srgba(BORDER_COLOR),
            glyph: Color::srgba(GLYPH_COLOR),
            resting_glyph: GLYPH_HIDDEN,
        }
    }
}

fn light(button: WindowButton, colors: &LightColors, palette: &Palette) -> El {
    outline_hovered(el(), palette)
        .key(button.id())
        .size(LIGHT_SIZE, LIGHT_SIZE)
        .radius(LIGHT_RADIUS)
        .border(LIGHT_BORDER, colors.border)
        .fill(colors.fill)
        .center()
        .child(
            text(button.glyph())
                .font(GLYPH_STYLE)
                .color(colors.glyph)
                .group_opacity(colors.resting_glyph, GLYPH_VISIBLE),
        )
        .on_press(move |shell: &mut Shell, tx: &mut Tx| match button {
            WindowButton::Minimize => tx.minimize(),
            WindowButton::Maximize => tx.toggle_maximized(),
            WindowButton::Close => match shell.close_requested() {
                CloseResponse::Close => tx.close_window(),
                CloseResponse::Defer => {}
            },
        })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use loom_cache::CacheError;
    use loom_domain::{MusicFolderId, OutputDeviceId, ServerId, Settings, Theme};
    use rune::{Env, Runtime, Shell as RuneShell};

    use super::{LIGHT_SIZE, WindowButton};
    use crate::fixtures::FakeConnector;
    use crate::shell::Shell;
    use crate::shell::test_support::{manual_runtime_on_frame, runtime_on_frame, startup};
    use crate::shell::title_bar::window_frame::WindowFrame;
    use crate::shell::window_close::{Closing, QUIT_SAVE_TIMEOUT};
    use crate::{ServerConnector, SettingsStore};

    const FRAME_STEP: f64 = 1.0 / 60.0;

    #[derive(Default)]
    struct CountingStore {
        saves: Arc<AtomicUsize>,
    }

    impl SettingsStore for CountingStore {
        fn save(&self, _: &Settings) -> Result<(), CacheError> {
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

    fn runtime() -> Runtime<Shell> {
        runtime_on_frame(WindowFrame::OwnControls, Env::default())
    }

    #[test]
    fn traffic_lights_keep_their_order_and_ids() {
        assert_eq!(
            WindowButton::ALL.map(WindowButton::id),
            ["window-minimize", "window-maximize", "window-close"],
        );
        let mut runtime = runtime();
        runtime.frame(0.0);
        let mut previous = f32::NEG_INFINITY;
        for button in WindowButton::ALL {
            let presented = runtime.presented(button.id());
            assert!(presented.is_some(), "{} is presented", button.id());
            if let Some((rect, _)) = presented {
                assert_eq!((rect[2], rect[3]), (LIGHT_SIZE, LIGHT_SIZE));
                assert!(
                    rect[0] > previous,
                    "{} follows the previous light",
                    button.id()
                );
                previous = rect[0];
            }
        }
    }

    #[test]
    fn close_light_closes_an_idle_window() {
        let mut runtime = runtime();
        runtime.frame(0.0);
        assert!(runtime.try_click(WindowButton::Close.id()).is_ok());
        assert_eq!(runtime.take_shell_request(), Some(RuneShell::Close));
        assert_eq!(runtime.state.closing, Closing::Closed);
    }

    #[test]
    fn close_light_waits_for_a_slow_save_before_quitting() {
        let store = Arc::new(CountingStore::default());
        let settings_store: Arc<dyn SettingsStore> = store.clone();
        let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::default());
        let (mut runtime, executor) = manual_runtime_on_frame(
            WindowFrame::OwnControls,
            startup(),
            connector,
            settings_store,
        );
        runtime.frame(0.0);
        runtime.update(|shell, _| shell.change_settings(|settings| settings.theme = Theme::Dark));
        assert!(runtime.try_click(WindowButton::Close.id()).is_ok());
        assert_eq!(runtime.state.closing, Closing::Saving);
        assert!(
            runtime.take_shell_request().is_none(),
            "the close is deferred"
        );
        assert_eq!(store.saves.load(Ordering::SeqCst), 0);
        runtime.frame(FRAME_STEP);
        assert_eq!(runtime.state.closing, Closing::Saving);
        assert!(runtime.take_shell_request().is_none());

        executor.run_pending();
        assert_eq!(store.saves.load(Ordering::SeqCst), 1);
        runtime.frame(FRAME_STEP);
        assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
        assert_eq!(runtime.state.closing, Closing::Closed);
        executor.advance(QUIT_SAVE_TIMEOUT);
        runtime.frame(FRAME_STEP);
        assert_eq!(runtime.take_shell_request(), None);
    }

    #[test]
    fn minimize_light_requests_a_minimize() {
        let mut runtime = runtime();
        runtime.frame(0.0);
        assert!(!runtime.core().host.minimize.field());
        assert!(runtime.try_click(WindowButton::Minimize.id()).is_ok());
        assert!(
            runtime.core().host.minimize.field(),
            "minimize reaches the shell"
        );
        assert!(runtime.take_shell_request().is_none());
    }

    #[test]
    fn maximize_light_requests_a_maximize() {
        let mut runtime = runtime();
        runtime.frame(0.0);
        assert!(!runtime.take_toggle_maximized());
        assert!(runtime.try_click(WindowButton::Maximize.id()).is_ok());
        assert!(
            runtime.take_toggle_maximized(),
            "maximize reaches the shell"
        );
        assert!(
            !runtime.take_toggle_maximized(),
            "the maximize request is consumed once"
        );
        assert!(runtime.take_shell_request().is_none());
    }
}
