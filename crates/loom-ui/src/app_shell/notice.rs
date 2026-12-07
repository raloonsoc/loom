use std::time::Duration;

use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString, Styled, Task, div, px,
};

use super::AppShell;
use crate::theme::palette;

pub(super) const NOTICE_ID: &str = "notice";
const NOTICE_DURATION: Duration = Duration::from_secs(4);
const NOTICE_TOP: f32 = 56.0;
const NOTICE_PADDING_X: f32 = 16.0;
const NOTICE_PADDING_Y: f32 = 10.0;
const NOTICE_RADIUS: f32 = 10.0;
const NOTICE_TEXT_SIZE: f32 = 13.0;

pub(super) struct Notice {
    pub(super) message: SharedString,
    _dismiss: Task<()>,
}

impl AppShell {
    pub(super) fn show_notice(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        let dismiss = cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(NOTICE_DURATION).await;
            if shell
                .update(cx, |shell, cx| {
                    shell.notice = None;
                    cx.notify();
                })
                .is_err()
            {
                tracing::debug!("the app shell closed before the notice expired");
            }
        });
        self.notice = Some(Notice {
            message: message.into(),
            _dismiss: dismiss,
        });
        cx.notify();
    }

    pub(super) fn render_notice(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let notice = self.notice.as_ref()?;
        Some(
            div()
                .absolute()
                .top(px(NOTICE_TOP))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .id(NOTICE_ID)
                        .px(px(NOTICE_PADDING_X))
                        .py(px(NOTICE_PADDING_Y))
                        .rounded(px(NOTICE_RADIUS))
                        .border_1()
                        .border_color(palette(cx).border)
                        .bg(palette(cx).surface)
                        .shadow_md()
                        .text_size(px(NOTICE_TEXT_SIZE))
                        .child(notice.message.clone()),
                ),
        )
    }
}
