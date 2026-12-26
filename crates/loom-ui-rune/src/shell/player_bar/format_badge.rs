use rune::{El, row, text};

use super::Shell;
use crate::ActiveTheme;
use crate::shared::playback_format::format_badge;
use crate::theme::{Veil, gpui_text_style, veil};

pub(super) const FORMAT_BADGE_KEY: &str = "now-playing-format";
const BADGE_TOP: f32 = 10.0;
const BADGE_HEIGHT: f32 = 22.0;
const BADGE_PADDING_X: f32 = 8.0;
const BADGE_RADIUS: f32 = 6.0;
const BADGE_TEXT_SIZE: f32 = 11.0;
const BADGE_GAP: f32 = 6.0;
const NORMAL: f32 = 400.0;
const MEDIUM: f32 = 500.0;

impl Shell {
    #[must_use]
    pub fn render_playback_format(
        &self,
        theme: &ActiveTheme,
        scale: f32,
        backdrop: bool,
    ) -> Option<El> {
        let player = self.player()?;
        let track = player.current()?;
        let stream = player
            .stream_format
            .as_ref()
            .filter(|stream| stream.track == track.id);
        let quality = stream.map_or(player.stream_quality, |stream| stream.quality);
        let badge = format_badge(&track.format, stream.map(|stream| stream.format), quality)?;
        let palette = &theme.palette;
        let surface = if backdrop {
            veil(palette, Veil::Faint)
        } else {
            palette.icon_surface
        };

        Some(
            row().pt(BADGE_TOP).child(
                row()
                    .key(FORMAT_BADGE_KEY)
                    .h(BADGE_HEIGHT)
                    .px(BADGE_PADDING_X)
                    .items_center()
                    .gap(BADGE_GAP)
                    .radius(BADGE_RADIUS)
                    .fill(surface.into())
                    .child(
                        text(badge.playing)
                            .font(gpui_text_style(BADGE_TEXT_SIZE, MEDIUM, scale))
                            .color(palette.text.into()),
                    )
                    .children(badge.source.map(|source| {
                        text(source)
                            .font(gpui_text_style(BADGE_TEXT_SIZE, NORMAL, scale))
                            .color(palette.muted_text.into())
                    })),
            ),
        )
    }
}
