use loom_domain::Track;
use rune::El;

use super::{ARTIST_LINK_KEY, ARTIST_SIZE, NORMAL};
use crate::Palette;
use crate::shell::artist_links;

pub(super) fn render(track: &Track, palette: &Palette, scale: f32) -> El {
    artist_links::render(
        &track.artists,
        ARTIST_LINK_KEY,
        ARTIST_SIZE,
        NORMAL,
        palette.muted_text,
        palette,
        scale,
    )
    .w_full()
    .wheel_passes_below()
}
