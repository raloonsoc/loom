use rune::{El, col};

use super::controls::{card, keycaps, row};
use crate::keymap::{PLAYBACK_SHORTCUTS, SHORTCUTS, Shortcut};
use crate::{ActiveTheme, Palette};

const NAVIGATION_TITLE: &str = "Navigation";
const NAVIGATION_SUBTITLE: &str = "Work while the library window is focused";
const PLAYBACK_TITLE: &str = "Playback";
const PLAYBACK_SUBTITLE: &str = "Work anywhere except while typing in a field";
const SECTIONS_GAP: f32 = 24.0;

pub(super) fn render(theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    col()
        .w_full()
        .gap(SECTIONS_GAP)
        .child(shortcut_card(
            NAVIGATION_TITLE,
            NAVIGATION_SUBTITLE,
            &SHORTCUTS,
            palette,
            scale,
        ))
        .child(shortcut_card(
            PLAYBACK_TITLE,
            PLAYBACK_SUBTITLE,
            &PLAYBACK_SHORTCUTS,
            palette,
            scale,
        ))
}

fn shortcut_card(
    title: &str,
    subtitle: &str,
    shortcuts: &[Shortcut],
    palette: &Palette,
    scale: f32,
) -> El {
    card(
        title,
        subtitle,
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
