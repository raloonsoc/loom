use rune::{El, col};

use super::controls::{keycaps, row, titled_card};
use crate::keymap::{PLAYBACK_SHORTCUTS, SHORTCUTS, Shortcut};
use crate::{ActiveTheme, Palette};

const NAVIGATION_TITLE: &str = "Navigation";
const PLAYBACK_TITLE: &str = "Playback";
const PLAYBACK_CAPTION: &str = "Work anywhere except while typing in a field";
const SECTIONS_GAP: f32 = 24.0;

pub(super) fn render(theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    col()
        .w_full()
        .gap(SECTIONS_GAP)
        .child(shortcut_card(
            NAVIGATION_TITLE,
            None,
            &SHORTCUTS,
            palette,
            scale,
        ))
        .child(shortcut_card(
            PLAYBACK_TITLE,
            Some(PLAYBACK_CAPTION),
            &PLAYBACK_SHORTCUTS,
            palette,
            scale,
        ))
}

fn shortcut_card(
    title: &str,
    caption: Option<&str>,
    shortcuts: &[Shortcut],
    palette: &Palette,
    scale: f32,
) -> El {
    titled_card(
        title,
        caption,
        shortcuts.iter().map(|shortcut| {
            row(
                shortcut.label,
                None,
                keycaps(shortcut.keys, palette, scale),
                palette,
                scale,
            )
        }),
        palette,
        scale,
    )
}
