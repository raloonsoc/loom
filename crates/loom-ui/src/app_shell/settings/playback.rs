use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled, TestSupportExt,
    div, px,
};
use loom_domain::ModeMemory;

use super::controls::{card, row, switch};
use crate::app_shell::AppShell;
use crate::app_shell::line_slider::render_line;
use crate::theme::palette;

const CARD_TITLE: &str = "Playback";
const CARD_SUBTITLE: &str = "Applies to every server";
const VOLUME_LABEL: &str = "Volume at startup";
const VOLUME_DESCRIPTION: &str = "Loom starts playing at this volume";
const MODES_LABEL: &str = "Remember shuffle and repeat";
const MODES_DESCRIPTION: &str = "Restore them the next time Loom opens";
pub(super) const STARTUP_VOLUME_ID: &str = "startup-volume";
pub(super) const REMEMBER_MODES_ID: &str = "remember-modes";
const PERCENT_SUFFIX: &str = "%";

const VOLUME_WIDTH: f32 = 160.0;
const VOLUME_GAP: f32 = 12.0;
const VOLUME_LABEL_WIDTH: f32 = 36.0;
const VOLUME_LABEL_SIZE: f32 = 12.0;

impl AppShell {
    pub(super) fn render_playback(&self, cx: &Context<Self>) -> AnyElement {
        let remember = self.settings.mode_memory == ModeMemory::Remember;
        card(
            CARD_TITLE,
            CARD_SUBTITLE,
            [
                row(
                    VOLUME_LABEL,
                    Some(VOLUME_DESCRIPTION),
                    div()
                        .flex()
                        .items_center()
                        .gap(px(VOLUME_GAP))
                        .child(
                            div()
                                .id(STARTUP_VOLUME_ID)
                                .test_support()
                                .w(px(VOLUME_WIDTH))
                                .child(render_line(&self.controls.startup_volume, false, cx)),
                        )
                        .child(
                            div()
                                .w(px(VOLUME_LABEL_WIDTH))
                                .text_size(px(VOLUME_LABEL_SIZE))
                                .text_color(palette(cx).muted_text)
                                .child(format!(
                                    "{}{PERCENT_SUFFIX}",
                                    self.settings.volume.percent()
                                )),
                        ),
                    cx,
                ),
                row(
                    MODES_LABEL,
                    Some(MODES_DESCRIPTION),
                    switch(
                        REMEMBER_MODES_ID,
                        remember,
                        |shell, cx| {
                            let memory = match shell.settings.mode_memory {
                                ModeMemory::Remember => ModeMemory::Forget,
                                ModeMemory::Forget => ModeMemory::Remember,
                            };
                            shell.set_mode_memory(memory, cx);
                        },
                        cx,
                    ),
                    cx,
                ),
            ],
            cx,
        )
        .into_any_element()
    }
}
