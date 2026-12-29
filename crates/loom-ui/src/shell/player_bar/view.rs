use std::time::Duration;

use crate::shell::cover_flight::{flying, now_playing_key};
use loom_audio::Command;
use loom_domain::{PlaybackState, RepeatMode, ShuffleMode, Track};
use rune::{Cursor, Cx, El, Spring, SurfaceFit, Transition, Tx, col, el, icon, row, text};

use super::super::library::Browser;
use super::stream_status::{self, STREAM_STATUS_KEY, StatusPlacement};
use super::volume::MAX_VOLUME_PERCENT;
use super::{Player, Shell, format_duration};
use crate::keymap::{
    CYCLE_REPEAT_KEYS, NEXT_TRACK_KEYS, PREVIOUS_TRACK_KEYS, TOGGLE_PLAYBACK_KEYS,
    TOGGLE_SHUFFLE_KEYS, shortcut_keycaps,
};
use crate::theme::gpui_text_style;
use crate::visual::button_press;
use crate::{
    ActiveTheme, IconName, LineSlider, LineSliderEvent, Palette, Rgba, SliderRange, glass_surface,
};

mod artists;

pub(super) const PROGRESS_KEY: &str = "player-progress";
pub(super) const BAR_KEY: &str = "player-bar";
const BAR_STACK_KEY: &str = "player-bar-stack";
pub(super) const SHUFFLE_KEY: &str = "player-shuffle";
pub(super) const PREVIOUS_KEY: &str = "player-previous";
pub(super) const TOGGLE_KEY: &str = "player-toggle";
pub(super) const NEXT_KEY: &str = "player-next";
pub(super) const REPEAT_KEY: &str = "player-repeat";
pub(super) const SHUFFLE_DOT_KEY: &str = "player-shuffle-dot";
pub(super) const REPEAT_DOT_KEY: &str = "player-repeat-dot";
pub(super) const REPEAT_ONE_MARK_KEY: &str = "player-repeat-one";
pub(in crate::shell) const BAR_COVER_KEY: &str = "player-cover";
pub(super) const BAR_TITLE_KEY: &str = "player-title";
pub(super) const VOLUME_ICON_KEY: &str = "player-volume-icon";
pub(in crate::shell) const EXPAND_KEY: &str = "player-expand";
pub(super) const VOLUME_KEY: &str = "player-volume";
pub(super) const BAR_INSET: f32 = 16.0;
const BAR_HEIGHT: f32 = 60.0;
const BAR_RADIUS: f32 = 16.0;
const STATUS_BAR_GAP: f32 = 8.0;
const BAR_PADDING_LEFT: f32 = 8.0;
const BAR_PADDING_RIGHT: f32 = 12.0;
const BAR_GAP: f32 = 20.0;
const COVER_SIZE: f32 = 44.0;
const COVER_RADIUS: f32 = 8.0;
const TRACK_WIDTH: f32 = 200.0;
const TRACK_GAP: f32 = 14.0;
const ARTIST_LINK_KEY: &str = "player-artist-link";
const TITLE_SIZE: f32 = 14.0;
const ARTIST_SIZE: f32 = 12.0;
const NORMAL: f32 = 400.0;
const MEDIUM: f32 = 500.0;
const CONTROL_SIZE: f32 = 15.0;
const CONTROL_GAP: f32 = 15.0;
const TOGGLE_SIZE: f32 = 34.0;
const TOGGLE_ICON_SIZE: f32 = 13.0;
const EXPAND_SIZE: f32 = 28.0;
const EXPAND_LABEL: &str = "Show now playing";
const PLAY_LABEL: &str = "Play";
const PAUSE_LABEL: &str = "Pause";
const PREVIOUS_LABEL: &str = "Previous track";
const NEXT_LABEL: &str = "Next track";
const SHUFFLE_ON_LABEL: &str = "Turn on shuffle";
const SHUFFLE_OFF_LABEL: &str = "Turn off shuffle";
const REPEAT_ALL_LABEL: &str = "Repeat all";
const REPEAT_ONE_LABEL: &str = "Repeat one";
const REPEAT_OFF_LABEL: &str = "Turn off repeat";
const TIME_SIZE: f32 = 11.0;
const TIME_WIDTH: f32 = 34.0;
const PROGRESS_GAP: f32 = 8.0;
pub(super) const PROGRESS_STEP: f32 = 0.001;
const UNKNOWN_TIME: &str = "–:––";
const LIVE_LABEL: &str = "LIVE";
const VOLUME_WIDTH: f32 = 64.0;
const VOLUME_GAP: f32 = 8.0;
const HOVER_OPACITY: f32 = 0.6;
const MODE_DOT_SIZE: f32 = 4.0;
const MODE_DOT_GAP: f32 = 3.0;
const REPEAT_ONE_MARK: &str = "1";
const REPEAT_ONE_MARK_RATIO: f32 = 0.5;
const REPEAT_ONE_MARK_WEIGHT: f32 = 700.0;
pub(super) const TABULAR_FEATURES: [([u8; 4], u16); 1] = [(*b"tnum", 1)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModeMark {
    Off,
    On,
    One,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ControlSizes {
    pub(super) gap: f32,
    pub(super) icon: f32,
    pub(super) toggle: f32,
    pub(super) toggle_icon: f32,
}

const BAR_CONTROLS: ControlSizes = ControlSizes {
    gap: CONTROL_GAP,
    icon: CONTROL_SIZE,
    toggle: TOGGLE_SIZE,
    toggle_icon: TOGGLE_ICON_SIZE,
};

pub(in crate::shell) fn render(
    browser: &Browser,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: f32,
) -> Option<El> {
    let player = browser.player.as_ref()?;
    let track = player.current()?;
    let palette = &theme.palette;
    let bar = row()
        .key(BAR_KEY)
        .h(BAR_HEIGHT)
        .pl(BAR_PADDING_LEFT)
        .pr(BAR_PADDING_RIGHT)
        .items_center()
        .gap(BAR_GAP)
        .hit()
        .wheel_passes_below()
        .on_background_press(|shell: &mut Shell, tx: &mut Tx| shell.expand_now_playing(tx));
    let bar = glass_surface(bar, BAR_RADIUS, palette)
        .child(render_track(browser, player, track, cx, palette, scale))
        .child(render_controls(player, palette, BAR_CONTROLS, false, scale))
        .child(render_progress(player, palette, scale))
        .children(super::bookmarks::render_resume_offer(
            player, palette, scale,
        ))
        .child(render_volume(player, palette))
        .child(render_expand(palette));
    match stream_status::render(
        player,
        STREAM_STATUS_KEY,
        StatusPlacement::Bar,
        palette,
        scale,
    ) {
        Some(status) => Some(
            col()
                .key(BAR_STACK_KEY)
                .pin(Some(BAR_INSET), None, Some(BAR_INSET), Some(BAR_INSET))
                .items_center()
                .gap(STATUS_BAR_GAP)
                .motion(Spring::NONE)
                .transition(Transition::none())
                .child(status)
                .child(bar.w_full()),
        ),
        None => Some(bar.pin(Some(BAR_INSET), None, Some(BAR_INSET), Some(BAR_INSET))),
    }
}

fn render_track(
    browser: &Browser,
    player: &Player,
    track: &Track,
    cx: &Cx<Shell>,
    palette: &Palette,
    scale: f32,
) -> El {
    let mut cover = el()
        .size(COVER_SIZE, COVER_SIZE)
        .shrink_by(0.0)
        .radius(COVER_RADIUS)
        .cursor(Cursor::Pointer)
        .fill(palette.icon_surface.into());
    if let Some(image) = track
        .cover_art
        .as_ref()
        .and_then(|id| browser.covers.image(id))
    {
        cover = cover.pixels_fit(image.pixels(), SurfaceFit::Fill);
    }
    let cover = flying(cover.key(BAR_COVER_KEY), &now_playing_key(&track.id));
    let title = player.marquee.render(
        &track.title,
        gpui_text_style(TITLE_SIZE, MEDIUM, scale),
        palette.text,
        player.state,
        cx,
    );
    let mut info = col().grow(1.0).min_w(0.0).child(
        col()
            .key(BAR_TITLE_KEY)
            .w_full()
            .cursor(Cursor::Pointer)
            .child(title),
    );
    if track.artists.display.is_some() {
        info = info.child(artists::render(track, palette, scale));
    }
    row()
        .w(TRACK_WIDTH)
        .shrink_by(0.0)
        .items_center()
        .gap(TRACK_GAP)
        .child(cover)
        .child(info)
}

pub(super) fn render_controls(
    player: &Player,
    palette: &Palette,
    sizes: ControlSizes,
    full_width: bool,
    scale: f32,
) -> El {
    let (toggle, toggle_label) = match player.state {
        PlaybackState::Playing | PlaybackState::Loading => (IconName::Pause, PAUSE_LABEL),
        PlaybackState::Paused | PlaybackState::Stopped => (IconName::Play, PLAY_LABEL),
    };
    let shuffle_label = match player.shuffle {
        ShuffleMode::On => SHUFFLE_OFF_LABEL,
        ShuffleMode::Off => SHUFFLE_ON_LABEL,
    };
    let repeat_label = match player.repeat {
        RepeatMode::Off => REPEAT_ALL_LABEL,
        RepeatMode::All => REPEAT_ONE_LABEL,
        RepeatMode::One => REPEAT_OFF_LABEL,
    };
    let shuffle_mark = match player.shuffle {
        ShuffleMode::On => ModeMark::On,
        ShuffleMode::Off => ModeMark::Off,
    };
    let repeat_mark = match player.repeat {
        RepeatMode::Off => ModeMark::Off,
        RepeatMode::All => ModeMark::On,
        RepeatMode::One => ModeMark::One,
    };
    let controls = row()
        .shrink_by(0.0)
        .items_center()
        .justify_between()
        .gap(sizes.gap)
        .child(
            control(
                SHUFFLE_KEY,
                shuffle_label,
                TOGGLE_SHUFFLE_KEYS,
                mode_glyph(
                    IconName::Shuffle,
                    shuffle_mark,
                    SHUFFLE_DOT_KEY,
                    sizes.icon,
                    palette,
                    scale,
                ),
                |shell, _| shell.toggle_shuffle(),
            )
            .checked(shuffle_mark != ModeMark::Off),
        )
        .child(control(
            PREVIOUS_KEY,
            PREVIOUS_LABEL,
            PREVIOUS_TRACK_KEYS,
            control_icon(IconName::Previous, sizes.icon, palette.text, palette),
            |shell, _| {
                shell.send_playback(Command::Previous);
            },
        ))
        .child(toggle_button(
            toggle,
            toggle_label,
            palette,
            sizes,
            |shell, _| {
                shell.toggle_playback();
            },
        ))
        .child(control(
            NEXT_KEY,
            NEXT_LABEL,
            NEXT_TRACK_KEYS,
            control_icon(IconName::Next, sizes.icon, palette.text, palette),
            |shell, _| {
                shell.send_playback(Command::Next);
            },
        ))
        .child(
            control(
                REPEAT_KEY,
                repeat_label,
                CYCLE_REPEAT_KEYS,
                mode_glyph(
                    IconName::Repeat,
                    repeat_mark,
                    REPEAT_DOT_KEY,
                    sizes.icon,
                    palette,
                    scale,
                ),
                |shell, _| shell.cycle_repeat(),
            )
            .checked(repeat_mark != ModeMark::Off),
        );
    if full_width {
        controls.w_full()
    } else {
        controls
    }
}

fn control(
    key: &'static str,
    label: &'static str,
    keys: &str,
    glyph: El,
    on_press: impl Fn(&mut Shell, &mut Tx) + 'static,
) -> El {
    let button = row()
        .key(key)
        .shrink_by(0.0)
        .items_center()
        .justify_center()
        .role("button")
        .label(label)
        .help(label)
        .help_keys(shortcut_keycaps(keys))
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .wheel_passes_below()
        .hover_group_pointer()
        .on_press(on_press)
        .child(glyph);
    button_press(button)
}

fn control_icon(glyph: IconName, size: f32, color: Rgba, palette: &Palette) -> El {
    icon(glyph.icon(), size)
        .color(color.into())
        .group_opacity(1.0, palette.hover_opacity(HOVER_OPACITY))
}

fn mode_glyph(
    glyph: IconName,
    mark: ModeMark,
    dot_key: &'static str,
    size: f32,
    palette: &Palette,
    scale: f32,
) -> El {
    let color = match mark {
        ModeMark::Off => palette.muted_control,
        ModeMark::On | ModeMark::One => palette.playing_accent,
    };
    let dot = (mark != ModeMark::Off).then(|| {
        row()
            .pin(Some(0.0), Some(size + MODE_DOT_GAP), Some(0.0), None)
            .justify_center()
            .child(
                el().key(dot_key)
                    .size(MODE_DOT_SIZE, MODE_DOT_SIZE)
                    .radius(MODE_DOT_SIZE / 2.0)
                    .fill(color.into())
                    .group_opacity(1.0, palette.hover_opacity(HOVER_OPACITY)),
            )
    });
    let one = (mark == ModeMark::One).then(|| {
        row()
            .key(REPEAT_ONE_MARK_KEY)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .center()
            .child(
                text(REPEAT_ONE_MARK)
                    .font(gpui_text_style(
                        size * REPEAT_ONE_MARK_RATIO,
                        REPEAT_ONE_MARK_WEIGHT,
                        scale,
                    ))
                    .color(color.into())
                    .group_opacity(1.0, palette.hover_opacity(HOVER_OPACITY)),
            )
    });
    row()
        .size(size, size)
        .shrink_by(0.0)
        .child(control_icon(glyph, size, color, palette))
        .children(one)
        .children(dot)
}

fn toggle_button(
    glyph: IconName,
    label: &'static str,
    palette: &Palette,
    sizes: ControlSizes,
    on_press: impl Fn(&mut Shell, &mut Tx) + 'static,
) -> El {
    let button = row()
        .key(TOGGLE_KEY)
        .size(sizes.toggle, sizes.toggle)
        .shrink_by(0.0)
        .items_center()
        .justify_center()
        .radius(sizes.toggle / 2.0)
        .fill(palette.accent.into())
        .role("button")
        .label(label)
        .help(label)
        .help_keys(shortcut_keycaps(TOGGLE_PLAYBACK_KEYS))
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .wheel_passes_below()
        .on_press(on_press)
        .child(icon(glyph.icon(), sizes.toggle_icon).color(palette.on_accent.into()));
    button_press(button)
}

fn render_expand(palette: &Palette) -> El {
    let button = row()
        .key(EXPAND_KEY)
        .size(EXPAND_SIZE, EXPAND_SIZE)
        .shrink_by(0.0)
        .items_center()
        .justify_center()
        .radius(EXPAND_SIZE / 2.0)
        .hover_fill(palette.hover_background.into())
        .role("button")
        .label(EXPAND_LABEL)
        .help(EXPAND_LABEL)
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .wheel_passes_below()
        .on_press(|shell: &mut Shell, tx: &mut Tx| shell.expand_now_playing(tx))
        .child(icon(IconName::Expand.icon(), CONTROL_SIZE).color(palette.text.into()));
    button_press(button)
}

fn render_progress(player: &Player, palette: &Palette, scale: f32) -> El {
    let time = |label: &str| {
        text(label)
            .w(TIME_WIDTH)
            .shrink_by(0.0)
            .font(gpui_text_style(TIME_SIZE, NORMAL, scale))
            .font_features(TABULAR_FEATURES)
            .color(palette.muted_text.into())
    };
    let elapsed = player.elapsed.get();
    let total = if player.current().is_some_and(Track::is_live) {
        LIVE_LABEL.to_owned()
    } else {
        player
            .duration()
            .map_or_else(|| UNKNOWN_TIME.to_owned(), format_duration)
    };
    let slider = SliderRange::new(0.0, 1.0, Some(PROGRESS_STEP)).map(|range| {
        LineSlider {
            range,
            value: player.progress.get(),
            disabled: player.duration().is_none(),
        }
        .render_live(
            PROGRESS_KEY,
            "Playback position",
            palette,
            &player.progress,
            &player.progress,
            Shell::on_progress_slider,
        )
        .wheel_passes_below()
    });
    row()
        .grow(1.0)
        .min_w(0.0)
        .items_center()
        .gap(PROGRESS_GAP)
        .child(time(&elapsed).live_text(&player.elapsed))
        .child(keeps_press(el().grow(1.0).min_w(0.0)).children(slider))
        .child(time(&total))
}

fn render_volume(player: &Player, palette: &Palette) -> El {
    let slider = SliderRange::new(0.0, f32::from(MAX_VOLUME_PERCENT), Some(1.0)).map(|range| {
        LineSlider {
            range,
            value: player.volume_level.get(),
            disabled: false,
        }
        .render_live(
            VOLUME_KEY,
            "Volume",
            palette,
            &player.volume_fraction,
            &player.volume_level,
            Shell::on_volume_slider,
        )
        .wheel_passes_below()
    });
    keeps_press(row())
        .shrink_by(0.0)
        .items_center()
        .gap(VOLUME_GAP)
        .child(
            row()
                .key(VOLUME_ICON_KEY)
                .child(icon(IconName::Volume.icon(), CONTROL_SIZE).color(palette.text.into())),
        )
        .children(slider.map(|slider| el().w(VOLUME_WIDTH).child(slider)))
}

fn keeps_press(area: El) -> El {
    area.wheel_passes_below()
        .on_background_press(|_: &mut Shell, tx: &mut Tx| tx.live_only())
}

impl Shell {
    pub(super) fn on_progress_slider(&mut self, event: LineSliderEvent, tx: &mut Tx) {
        let mut sought = false;
        let mut moved_line = false;
        {
            let Some(player) = self.player_mut() else {
                return;
            };
            match event {
                LineSliderEvent::Change(value) => {
                    player.seeking = true;
                    player.progress.set(value);
                }
                LineSliderEvent::Release(fraction) => {
                    player.seeking = false;
                    if player.state != PlaybackState::Stopped
                        && let Some(duration) = player.duration()
                    {
                        let target =
                            Duration::from_secs_f32((duration.as_secs_f32() * fraction).round());
                        player.send(Command::Seek(target));
                        moved_line = player.show_seek_position(target);
                        sought = true;
                    }
                }
            }
        }
        if sought {
            self.media_changed();
        }
        if !moved_line {
            tx.live_only();
        }
    }
}
