use rune::{El, row, text};

use super::Shell;
use super::sheet::SheetScale;
use crate::ActiveTheme;
use crate::playback_format::format_badge;

pub(super) const FORMAT_BADGE_KEY: &str = "now-playing-format";
const TEXT_SIZE: f32 = 12.0;
const GAP: f32 = 6.0;
const NORMAL: f32 = 400.0;
const SEMIBOLD: f32 = 600.0;

impl Shell {
    #[must_use]
    pub(in crate::shell) fn render_playback_format(
        &self,
        theme: &ActiveTheme,
        scale: SheetScale,
    ) -> Option<El> {
        let player = self.player()?;
        let track = player.current()?;
        let stream = player
            .stream_format
            .as_ref()
            .filter(|stream| stream.track == track.id);
        let quality = stream.map_or(player.stream_quality, |stream| stream.quality);
        let badge = format_badge(&track.format, stream.map(|stream| stream.format), quality)?;
        let color = theme.palette.muted_text.into();

        Some(
            row()
                .key(FORMAT_BADGE_KEY)
                .min_w(0.0)
                .items_center()
                .gap(scale.px(GAP))
                .child(
                    text(badge.playing)
                        .truncate()
                        .font(scale.text(TEXT_SIZE, SEMIBOLD))
                        .color(color),
                )
                .children(badge.source.map(|source| {
                    text(source)
                        .truncate()
                        .font(scale.text(TEXT_SIZE, NORMAL))
                        .color(color)
                })),
        )
    }
}
