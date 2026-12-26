use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, TestSupportExt, div,
    px,
};
use loom_domain::Track;

use crate::playback_format::format_badge;

use super::PlayerBar;
use crate::app_shell::immersive::Immersion;
use crate::theme::{Veil, palette, veil};

pub(super) const FORMAT_BADGE_ID: &str = "now-playing-format";
const BADGE_TOP: f32 = 10.0;
const BADGE_HEIGHT: f32 = 22.0;
const BADGE_PADDING_X: f32 = 8.0;
const BADGE_RADIUS: f32 = 6.0;
const BADGE_TEXT_SIZE: f32 = 11.0;
const BADGE_GAP: f32 = 6.0;
impl PlayerBar {
    pub(super) fn render_format_badge(
        &self,
        track: &Track,
        immersion: Immersion,
        cx: &App,
    ) -> Option<impl IntoElement + use<>> {
        let played = self
            .stream_format
            .as_ref()
            .filter(|played| played.track == track.id);
        let quality = played.map_or(self.stream_quality, |played| played.quality);
        let badge = format_badge(&track.format, played.map(|played| played.format), quality)?;
        let theme = palette(cx);
        let surface = if immersion.backdrop {
            veil(theme, Veil::Faint)
        } else {
            theme.icon_surface
        };
        Some(
            div().pt(px(BADGE_TOP)).flex().child(
                div()
                    .id(FORMAT_BADGE_ID)
                    .test_support()
                    .h(px(BADGE_HEIGHT))
                    .px(px(BADGE_PADDING_X))
                    .flex()
                    .items_center()
                    .gap(px(BADGE_GAP))
                    .rounded(px(BADGE_RADIUS))
                    .bg(surface)
                    .text_size(px(BADGE_TEXT_SIZE))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(badge.playing),
                    )
                    .when_some(badge.source, |pill, source| {
                        pill.child(div().text_color(theme.muted_text).child(source))
                    }),
            ),
        )
    }
}
