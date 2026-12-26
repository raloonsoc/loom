use rune::{CloseResponse, Color, Cx, El, TextStyle, Tx, el, row, text};

use crate::shell::Shell;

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

pub(super) fn render(cx: &Cx<Shell>) -> El {
    let active = cx.window_focused();
    row()
        .hover_group()
        .items_center()
        .gap(LIGHT_GAP)
        .children(WindowButton::ALL.map(|button| light(button, active)))
}

fn light(button: WindowButton, active: bool) -> El {
    el().key(button.id())
        .size(LIGHT_SIZE, LIGHT_SIZE)
        .radius(LIGHT_RADIUS)
        .border(LIGHT_BORDER, Color::srgba(BORDER_COLOR))
        .fill(if active {
            button.color()
        } else {
            Color::srgba(INACTIVE_COLOR)
        })
        .center()
        .child(
            text(button.glyph())
                .font(GLYPH_STYLE)
                .color(Color::srgba(GLYPH_COLOR))
                .group_opacity(GLYPH_HIDDEN, GLYPH_VISIBLE),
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
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use loom_domain::WindowMaterial;
    use rune::{Env, Runtime, Shell as RuneShell};

    use super::{LIGHT_SIZE, WindowButton};
    use crate::app;
    use crate::shell::window_close::{Closing, QUIT_SAVE_TIMEOUT};
    use crate::shell::{INITIAL_SIZE, SaveJob, Shell};

    const FRAME_STEP: f64 = 1.0 / 60.0;
    const POLL_INTERVAL: Duration = Duration::from_millis(5);
    const PRE_RELEASE_SETTLE: Duration = Duration::from_millis(100);
    const SIGNAL_DEADLINE: Duration = Duration::from_secs(1);
    const EARLY_QUIT_DEADLINE: Duration = Duration::from_millis(500);

    fn runtime(save: Option<SaveJob>) -> Runtime<Shell> {
        app(WindowMaterial::Opaque, save).headless_runtime(INITIAL_SIZE, Env::default())
    }

    fn wait_for_shell_request(
        runtime: &mut Runtime<Shell>,
        deadline: Duration,
    ) -> Option<RuneShell> {
        let until = Instant::now() + deadline;
        while Instant::now() < until {
            runtime.frame(FRAME_STEP);
            if let Some(request) = runtime.take_shell_request() {
                return Some(request);
            }
            std::thread::sleep(POLL_INTERVAL);
        }
        None
    }

    fn settle_without_shell_request(runtime: &mut Runtime<Shell>, span: Duration) -> bool {
        let until = Instant::now() + span;
        while Instant::now() < until {
            runtime.frame(FRAME_STEP);
            if runtime.take_shell_request().is_some() {
                return false;
            }
            std::thread::sleep(POLL_INTERVAL);
        }
        true
    }

    #[test]
    fn traffic_lights_keep_their_order_and_ids() {
        assert_eq!(
            WindowButton::ALL.map(WindowButton::id),
            ["window-minimize", "window-maximize", "window-close"],
        );
        let mut runtime = runtime(None);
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
        let mut runtime = runtime(None);
        runtime.frame(0.0);
        assert!(runtime.try_click(WindowButton::Close.id()).is_ok());
        assert_eq!(runtime.take_shell_request(), Some(RuneShell::Close));
        assert_eq!(runtime.state.closing, Closing::Closed);
    }

    #[test]
    fn close_light_waits_for_a_slow_save_before_quitting() {
        let (started, save_started) = mpsc::channel::<()>();
        let (release, wait) = mpsc::channel::<()>();
        let (finished, save_finished) = mpsc::channel::<()>();
        let save: SaveJob = Box::new(move || {
            started.send(()).unwrap_or(());
            wait.recv().unwrap_or(());
            finished.send(()).unwrap_or(());
        });
        let mut runtime = runtime(Some(save));
        runtime.frame(0.0);
        let started_at = Instant::now();
        assert!(runtime.try_click(WindowButton::Close.id()).is_ok());
        assert!(
            save_started.recv_timeout(SIGNAL_DEADLINE).is_ok(),
            "the save job started"
        );
        assert_eq!(runtime.state.closing, Closing::Saving);
        assert!(
            runtime.take_shell_request().is_none(),
            "the close is deferred"
        );
        assert!(
            settle_without_shell_request(&mut runtime, PRE_RELEASE_SETTLE),
            "nothing quits before the save is released"
        );
        assert_eq!(runtime.state.closing, Closing::Saving);

        assert!(release.send(()).is_ok());
        assert!(
            save_finished.recv_timeout(SIGNAL_DEADLINE).is_ok(),
            "the save job finished"
        );
        assert_eq!(
            wait_for_shell_request(&mut runtime, EARLY_QUIT_DEADLINE),
            Some(RuneShell::Quit)
        );
        assert!(
            started_at.elapsed() < QUIT_SAVE_TIMEOUT,
            "the save quits before the timeout"
        );
        assert_eq!(runtime.state.closing, Closing::Closed);
    }

    #[test]
    fn minimize_light_requests_a_minimize() {
        let mut runtime = runtime(None);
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
        let mut runtime = runtime(None);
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
