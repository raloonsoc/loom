use loom_domain::{AlbumId, PlaybackState};
use rune::{Cursor, El, Spring, Tx, el, icon, row};

use super::Shell;
use crate::theme::{WHITE, hex};
use crate::visual::{MarkMotion, button_press, playing_bars};
use crate::{IconName, Palette, Rgba, shadow_sm};

pub(super) const NOW_PLAYING_TOGGLE_KEY: &str = "album-card-toggle";
const PLAY_KEY: &str = "album-card-play";
const PLAY_LABEL: &str = "Play";
const PAUSE_LABEL: &str = "Pause";
const PLAYING_MARK_KEY: &str = "playing-mark";
const PLAYING_BADGE_KEY: &str = "playing-badge";
const CORNER_GAP: f32 = 10.0;
const BUTTON_SIZE: f32 = 40.0;
const BUTTON_ICON_SIZE: f32 = 17.0;
const BADGE_HEIGHT: f32 = 26.0;
const BADGE_PADDING_X: f32 = 9.0;
const BADGE_FILL: Rgba = hex(0x140c_0eb8);
const VEIL_FILL: Rgba = hex(0x140c_0e99);

pub(super) type PlayingNow = (PlaybackState, MarkMotion);

pub(super) fn play_button(album: &AlbumId, name: &str, palette: &Palette) -> El {
    let album = album.clone();
    corner_button(PLAY_KEY, IconName::Play, palette)
        .label(format!("{PLAY_LABEL} {name}"))
        .on_press(move |shell: &mut Shell| shell.play_album(album.clone()))
        .group_opacity(0.0, 1.0)
}

pub(super) fn playing_marks((state, motion): PlayingNow, palette: &Palette) -> [El; 2] {
    let (glyph, label) = match state {
        PlaybackState::Playing | PlaybackState::Loading => (IconName::Pause, PAUSE_LABEL),
        PlaybackState::Paused | PlaybackState::Stopped => (IconName::Play, PLAY_LABEL),
    };
    let badge = row()
        .key(PLAYING_BADGE_KEY)
        .pin(Some(CORNER_GAP), None, None, Some(CORNER_GAP))
        .h(BADGE_HEIGHT)
        .px(BADGE_PADDING_X)
        .items_center()
        .radius(BADGE_HEIGHT / 2.0)
        .motion(Spring::NONE)
        .fill(over_a_cover(BADGE_FILL, palette).into())
        .child(bars(motion, palette));
    let toggle = corner_button(NOW_PLAYING_TOGGLE_KEY, glyph, palette)
        .label(label)
        .on_press(|shell: &mut Shell, tx: &mut Tx| {
            shell.toggle_playback();
            tx.live_only();
        });
    [badge, toggle]
}

pub(super) fn playing_veil(motion: MarkMotion, radius: f32, palette: &Palette) -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .radius(radius)
        .motion(Spring::NONE)
        .fill(over_a_cover(VEIL_FILL, palette).into())
        .child(bars(motion, palette))
}

fn over_a_cover(fill: Rgba, palette: &Palette) -> Rgba {
    palette.contrast.theme().map_or(fill, |theme| theme.window)
}

fn bars(motion: MarkMotion, palette: &Palette) -> El {
    let ink = palette.contrast.theme().map_or(WHITE, |theme| theme.text);
    playing_bars(PLAYING_MARK_KEY, ink, motion)
}

fn corner_button(key: &'static str, glyph: IconName, palette: &Palette) -> El {
    let button = button_press(
        row()
            .key(key)
            .size(BUTTON_SIZE, BUTTON_SIZE)
            .shrink_by(0.0)
            .pin(None, None, Some(CORNER_GAP), Some(CORNER_GAP))
            .center()
            .radius(BUTTON_SIZE / 2.0)
            .fill(palette.accent.into())
            .cursor(Cursor::Pointer)
            .motion(Spring::NONE)
            .role("button")
            .focusable(false)
            .child(icon(glyph.icon(), BUTTON_ICON_SIZE).color(palette.on_accent.into())),
    );
    shadow_sm(button, palette)
}
