use std::time::Duration;

use rune::{El, Spring, row, text};

use super::Shell;
use crate::ActiveTheme;
use crate::background::{Change, Task};
use crate::shadow_md;
use crate::theme::gpui_text_style;

pub const NOTICE_KEY: &str = "notice";
const NOTICE_LAYER_KEY: &str = "notice-layer";
const NOTICE_DISMISS_TASK: &str = "loom-notice-dismiss";
const NOTICE_DURATION: Duration = Duration::from_secs(4);
const NOTICE_TOP: f32 = 56.0;
const NOTICE_PADDING_X: f32 = 16.0;
const NOTICE_PADDING_Y: f32 = 10.0;
const NOTICE_RADIUS: f32 = 10.0;
const NOTICE_BORDER: f32 = 1.0;
const NOTICE_TEXT_SIZE: f32 = 13.0;
const NOTICE_TEXT_WEIGHT: f32 = 400.0;

pub struct Notice {
    pub message: String,
    _dismiss: Option<Task>,
}

impl Shell {
    pub fn show_notice(&mut self, message: impl Into<String>) {
        let dismiss =
            match self
                .background
                .after(NOTICE_DISMISS_TASK, NOTICE_DURATION, |shell, _| {
                    shell.notice = None;
                    Change::Visible
                }) {
                Ok(task) => Some(task),
                Err(error) => {
                    tracing::warn!(%error, "could not schedule the notice timeout");
                    None
                }
            };
        self.notice = Some(Notice {
            message: message.into(),
            _dismiss: dismiss,
        });
    }
}

pub(super) fn render(notice: &Notice, theme: &ActiveTheme, scale: f32) -> El {
    let inner = row()
        .key(NOTICE_KEY)
        .items_center()
        .px(NOTICE_PADDING_X)
        .py(NOTICE_PADDING_Y)
        .radius(NOTICE_RADIUS)
        .border_layout()
        .border(NOTICE_BORDER, theme.palette.border.into())
        .fill(theme.palette.surface.into())
        .child(
            text(notice.message.clone())
                .font(gpui_text_style(NOTICE_TEXT_SIZE, NOTICE_TEXT_WEIGHT, scale))
                .color(theme.palette.text.into()),
        );
    row()
        .key(NOTICE_LAYER_KEY)
        .pin(Some(0.0), Some(NOTICE_TOP), Some(0.0), None)
        .justify_center()
        .motion(Spring::NONE)
        .child(shadow_md(inner, &theme.palette))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use rune::Runtime;

    use super::{NOTICE_DURATION, NOTICE_KEY, NOTICE_TOP};
    use crate::background::manual::ManualExecutor;
    use crate::fixtures::{FakeConnector, MemorySettings};
    use crate::shell::test_support::{manual_runtime as build_runtime, startup};
    use crate::shell::{INITIAL_SIZE, Shell};

    fn manual_runtime() -> (Runtime<Shell>, Arc<ManualExecutor>) {
        build_runtime(
            startup(),
            Arc::new(FakeConnector::default()),
            Arc::new(MemorySettings::default()),
        )
    }

    fn notice_message(runtime: &Runtime<Shell>) -> Option<&str> {
        runtime
            .state
            .notice
            .as_ref()
            .map(|notice| notice.message.as_str())
    }

    #[test]
    fn a_notice_replaces_the_previous_one_and_restarts_its_timeout() {
        let (mut runtime, executor) = manual_runtime();
        runtime.frame(0.0);
        runtime.update(|shell, _| shell.show_notice("first"));
        runtime.frame(0.0);
        assert_eq!(notice_message(&runtime), Some("first"));

        executor.advance(Duration::from_secs(3));
        runtime.frame(0.0);
        runtime.update(|shell, _| shell.show_notice("second"));
        runtime.frame(0.0);
        assert_eq!(notice_message(&runtime), Some("second"));

        executor.advance(Duration::from_secs(1));
        runtime.frame(0.0);
        assert_eq!(notice_message(&runtime), Some("second"));

        let remaining = NOTICE_DURATION.saturating_sub(Duration::from_secs(1));
        executor.advance(remaining.saturating_sub(Duration::from_millis(1)));
        runtime.frame(0.0);
        assert_eq!(notice_message(&runtime), Some("second"));

        executor.advance(Duration::from_millis(1));
        runtime.frame(0.0);
        assert_eq!(notice_message(&runtime), None);
    }

    #[test]
    fn a_notice_sits_below_the_title_bar_centred_in_the_window() {
        let (mut runtime, _) = manual_runtime();
        runtime.frame(0.0);
        runtime.update(|shell, _| shell.show_notice("Saved"));
        runtime.frame(0.0);
        let presented = runtime.presented(NOTICE_KEY);
        assert!(presented.is_some(), "the notice is presented");
        if let Some((rect, _)) = presented {
            assert_eq!(rect[1], NOTICE_TOP);
            assert!(((rect[0] + rect[2] / 2.0) - INITIAL_SIZE.0 / 2.0).abs() <= 1.0);
        }
    }
}
