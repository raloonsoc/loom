use rune::{El, row, text};

use super::Shell;
use super::sheet::SheetScale;
use crate::ActiveTheme;
use crate::playback_format::format_badge;
use crate::theme::{Veil, veil};

pub(super) const FORMAT_BADGE_KEY: &str = "now-playing-format";
const BADGE_HEIGHT: f32 = 22.0;
const BADGE_PADDING_X: f32 = 8.0;
const BADGE_RADIUS: f32 = 6.0;
const BADGE_TEXT_SIZE: f32 = 11.0;
const BADGE_GAP: f32 = 6.0;
const NORMAL: f32 = 400.0;
const MEDIUM: f32 = 500.0;

impl Shell {
    #[must_use]
    pub(in crate::shell) fn render_playback_format(
        &self,
        theme: &ActiveTheme,
        scale: SheetScale,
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
            row()
                .key(FORMAT_BADGE_KEY)
                .h(scale.px(BADGE_HEIGHT))
                .px(scale.px(BADGE_PADDING_X))
                .items_center()
                .gap(scale.px(BADGE_GAP))
                .radius(scale.px(BADGE_RADIUS))
                .fill(surface.into())
                .child(
                    text(badge.playing)
                        .font(scale.text(BADGE_TEXT_SIZE, MEDIUM))
                        .color(palette.text.into()),
                )
                .children(badge.source.map(|source| {
                    text(source)
                        .font(scale.text(BADGE_TEXT_SIZE, NORMAL))
                        .color(palette.muted_text.into())
                })),
        )
    }
}
