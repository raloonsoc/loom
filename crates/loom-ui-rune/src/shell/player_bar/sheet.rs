use std::time::{Duration, SystemTime};

use loom_domain::PlaybackState;
use rune::{
    Anim, Beat, Cursor, Cx, El, ScrollSpec, Spring, SurfaceFit, Transition, Tx, col, el, icon, row,
    text,
};

use super::super::immersive::Immersion;
use super::view::{self, ControlSizes, PROGRESS_KEY, TABULAR_FEATURES, VOLUME_KEY};
use super::{Player, Sheet, Shell};
use crate::ActiveTheme;
use crate::background::Change;
use crate::shell::library::Browser;
use crate::theme::gpui_text_style;
use crate::visual::entrance::{entrance, rise};
use crate::visual::{LineSlider, SliderRange, shadow_layer};
use crate::{CoverCache, IconName, Palette};

pub(in crate::shell) const SHEET_KEY: &str = "now-playing-sheet";
pub(in crate::shell) const COLLAPSE_KEY: &str = "now-playing-collapse";
pub(in crate::shell) const NOW_PLAYING_LABEL: &str = "Now playing";
pub(in crate::shell) const SHEET_SLIDE: Duration = Duration::from_millis(320);
pub(in crate::shell) const TRACK_REVEAL_KEY: &str = "now-playing-track";
pub(in crate::shell) const TRACK_REVEAL: Duration = Duration::from_millis(420);
const TRACK_RISE: f32 = 12.0;
const TRACK_RISE_BEATS: [Beat; 2] = rise(TRACK_REVEAL, TRACK_RISE);
const ARTIST_SEPARATOR: &str = " · ";
const SHEET_CLOSE_TASK: &str = "loom-close-now-playing";
const WAKE_FRAME: Duration = Duration::from_millis(16);

pub(in crate::shell) const PLAYING_COLUMN_KEY: &str = "now-playing-column";
const SHEET_CONTROLS: ControlSizes = ControlSizes {
    gap: 0.0,
    icon: 20.0,
    toggle: 56.0,
    toggle_icon: 20.0,
};
const COLUMN_WIDTH: f32 = 400.0;
const COLUMN_PADDING_Y: f32 = 40.0;
const COVER_RADIUS: f32 = 20.0;
const COVER_SHADOW_OFFSET_Y: f32 = 24.0;
const COVER_SHADOW_BLUR: f32 = 48.0;
const PLACEHOLDER_ICON_SIZE: f32 = 64.0;
const TITLE_TOP: f32 = 32.0;
const TITLE_SIZE: f32 = 24.0;
const BOLD: f32 = 700.0;
const SUBTITLE_SIZE: f32 = 15.0;
const NORMAL: f32 = 400.0;
const SUBTITLE_TOP: f32 = 2.0;
const PROGRESS_TOP: f32 = 24.0;
const TIME_SIZE: f32 = 11.0;
const CONTROLS_TOP: f32 = 24.0;
const CONTROLS_PADDING_X: f32 = 20.0;
const VOLUME_TOP: f32 = 28.0;
const VOLUME_GAP: f32 = 12.0;
const VOLUME_ICON_SIZE: f32 = 16.0;
const COLLAPSE_INSET: f32 = 16.0;
const COLLAPSE_SIZE: f32 = 32.0;
const COLLAPSE_ICON_SIZE: f32 = 18.0;
const HALF: f32 = 0.5;

impl Player {
    pub(super) fn set_sheet(&mut self, sheet: Sheet, now: SystemTime) {
        if self.sheet == sheet {
            return;
        }
        self.sheet = sheet;
        self.sheet_from = self.immersion.get().shown;
        self.sheet_since = now;
        if sheet != Sheet::Open {
            self.output.close();
        }
    }

    #[cfg(test)]
    pub(super) fn immersion(&self) -> Immersion {
        self.immersion.get()
    }

    pub(in crate::shell) fn update_immersion(
        &self,
        covers: &CoverCache<Shell>,
        window_active: bool,
        reduced: bool,
        now: SystemTime,
        cx: &Cx<Shell>,
    ) -> Immersion {
        let cover = self.current().and_then(|track| track.cover_art.as_ref());
        self.backdrop.follow_cover(covers, cover, now);
        let progress = if reduced {
            1.0
        } else {
            let elapsed = now
                .duration_since(self.sheet_since)
                .unwrap_or_default()
                .as_secs_f32();
            (elapsed / SHEET_SLIDE.as_secs_f32()).min(1.0)
        };
        let eased = crate::visual::easing::EASE_OUT_QUINT.eval(progress);
        let shown = match self.sheet {
            Sheet::Closed => 0.0,
            Sheet::Open => self.sheet_from + (1.0 - self.sheet_from) * eased,
            Sheet::Closing => self.sheet_from * (1.0 - eased),
        };
        let backdrop = self.backdrop.shade_cover().is_some();
        let sliding = self.sheet != Sheet::Closed && progress < 1.0;
        let crossfading = backdrop && shown > 0.0 && self.backdrop.fading(now);
        let immersion = Immersion {
            shown,
            backdrop,
            moving: sliding || crossfading,
        };
        self.immersion.set(immersion);
        let running = immersion.level() > 0.0
            && window_active
            && self.state == PlaybackState::Playing
            && !reduced;
        self.backdrop.set_running(running, now);
        self.backdrop.apply_turn(now);
        if immersion.moving {
            cx.wake_at_wall_time(now + WAKE_FRAME);
        }
        immersion
    }
}

impl Shell {
    pub(in crate::shell) fn expand_now_playing(&mut self, tx: &mut Tx) {
        if self.player().is_none() {
            return;
        }
        self.open_sheet_at(tx.wall_time());
    }

    pub(crate) fn open_sheet_at(&mut self, now: SystemTime) {
        if self.player().is_none() {
            return;
        }
        if let Some(cover) = self
            .player()
            .and_then(|player| player.current())
            .and_then(|track| track.cover_art.clone())
            && let Some(browser) = self.browser_mut()
        {
            browser.covers.request_colors(&cover);
        }
        if let Some(player) = self.player_mut() {
            player.sheet_closing = None;
            player.set_sheet(Sheet::Open, now);
        }
        self.refresh_playback_outputs();
    }

    pub(in crate::shell) fn collapse_now_playing(&mut self, tx: &mut Tx) {
        if self.motion_reduced() {
            tx.instant();
        }
        self.collapse_now_playing_at(tx.wall_time());
    }

    pub(in crate::shell) fn collapse_now_playing_at(&mut self, now: SystemTime) {
        let Some(owner) = self.browser().map(|browser| browser.id) else {
            return;
        };
        let reduced = self.motion_reduced();
        let Some(player) = self
            .browser_owned_mut(owner)
            .and_then(|browser| browser.player.as_mut())
        else {
            return;
        };
        if player.sheet != Sheet::Open {
            return;
        }
        if reduced {
            player.set_sheet(Sheet::Closed, now);
            return;
        }
        player.set_sheet(Sheet::Closing, now);
        let closing = self
            .background
            .after(SHEET_CLOSE_TASK, SHEET_SLIDE, move |shell, tx| {
                let Some(player) = shell
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.player.as_mut())
                else {
                    return Change::Silent;
                };
                if player.sheet != Sheet::Closing {
                    return Change::Silent;
                }
                player.set_sheet(Sheet::Closed, tx.wall_time());
                Change::Visible
            });
        match closing {
            Ok(task) => {
                if let Some(player) = self
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.player.as_mut())
                {
                    player.sheet_closing = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not close the now playing sheet"),
        }
    }

    pub(crate) fn seek_to(&mut self, target: Duration) {
        let Some(player) = self.player_mut() else {
            return;
        };
        player.send(loom_audio::Command::Seek(target));
        player.show_position(target);
        self.media_changed();
    }
}

pub(super) fn render(
    shell: &Shell,
    browser: &Browser,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: f32,
    immersion: Immersion,
) -> Option<El> {
    let player = browser.player.as_ref()?;
    if player.sheet == Sheet::Closed {
        return None;
    }
    Some(render_sheet(
        shell, browser, player, cx, theme, scale, immersion,
    ))
}

fn render_sheet(
    shell: &Shell,
    browser: &Browser,
    player: &Player,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: f32,
    immersion: Immersion,
) -> El {
    let palette = &theme.palette;
    let sheet = el()
        .key(SHEET_KEY)
        .pin_frac(Some(0.0), Some(1.0 - immersion.shown), Some(0.0), None)
        .h_full()
        .motion(Spring::NONE)
        .transition(Transition::none())
        .hit()
        .wheel_passes_below()
        .on_background_press(|_: &mut Shell, tx: &mut Tx| tx.live_only());
    let sheet = if immersion.backdrop {
        sheet.opacity(immersion.shown).opacity_motion(Anim::INSTANT)
    } else {
        sheet.fill(palette.sheet_surface.into())
    };
    sheet
        .child(render_playing_column(
            shell, browser, player, cx, theme, scale, immersion,
        ))
        .children(shell.render_side_panel(
            cx,
            theme,
            scale,
            immersion.backdrop,
            immersion.chrome(palette.sheet_panel),
        ))
}

fn render_playing_column(
    shell: &Shell,
    browser: &Browser,
    player: &Player,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: f32,
    immersion: Immersion,
) -> El {
    let palette = &theme.palette;
    let column = col()
        .key(PLAYING_COLUMN_KEY)
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .scroll(ScrollSpec::default())
        .transition(Transition::none())
        .child(render_collapse(palette));
    let Some(track) = player.current() else {
        return column;
    };
    let cover = track
        .cover_art
        .as_ref()
        .and_then(|id| browser.covers.image(id));
    let subtitle = [track.artists.display.as_deref(), track.album.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(ARTIST_SEPARATOR);
    let title = player.sheet_title_marquee.render(
        &track.title,
        gpui_text_style(TITLE_SIZE, BOLD, scale),
        palette.text,
        player.state,
        cx,
    );
    let subtitle = player.sheet_subtitle_marquee.render(
        &subtitle,
        gpui_text_style(SUBTITLE_SIZE, NORMAL, scale),
        palette.muted_text,
        player.state,
        cx,
    );
    let reveal = col()
        .key(TRACK_REVEAL_KEY)
        .w_full()
        .transition(Transition::none())
        .child(render_cover(cover, palette))
        .child(el().pt(TITLE_TOP).w_full().child(title))
        .child(el().pt(SUBTITLE_TOP).w_full().child(subtitle));
    let reveal = entrance(
        format!("{TRACK_REVEAL_KEY}-{}", track.id),
        el().child(reveal),
        &TRACK_RISE_BEATS,
    );
    let format = shell.render_playback_format(theme, scale, immersion.backdrop);
    let controls = el()
        .pt(CONTROLS_TOP)
        .px(CONTROLS_PADDING_X)
        .w_full()
        .child(view::render_controls(player, palette, SHEET_CONTROLS, true));
    column.child(
        col()
            .min_h_frac(1.0)
            .w_full()
            .py(COLUMN_PADDING_Y)
            .items_center()
            .justify_center()
            .transition(Transition::none())
            .child(
                col()
                    .w(COLUMN_WIDTH)
                    .max_w_full()
                    .transition(Transition::none())
                    .child(reveal)
                    .children(format)
                    .child(render_progress(player, palette, scale))
                    .child(controls)
                    .child(render_volume(shell, player, theme, scale)),
            ),
    )
}

fn render_collapse(palette: &Palette) -> El {
    el().pin(Some(COLLAPSE_INSET), Some(COLLAPSE_INSET), None, None)
        .transition(Transition::none())
        .child(
            row()
                .key(COLLAPSE_KEY)
                .size(COLLAPSE_SIZE, COLLAPSE_SIZE)
                .shrink_by(0.0)
                .center()
                .radius(COLLAPSE_SIZE * HALF)
                .motion(Spring::NONE)
                .wheel_passes_below()
                .cursor(Cursor::Pointer)
                .hover_fill(palette.hover_background.into())
                .on_press(|shell: &mut Shell, tx: &mut Tx| shell.collapse_now_playing(tx))
                .child(
                    icon(IconName::Collapse.icon(), COLLAPSE_ICON_SIZE).color(palette.text.into()),
                ),
        )
}

fn render_cover(cover: Option<&rune::Image>, palette: &Palette) -> El {
    let frame = row()
        .w_full()
        .aspect_ratio(1.0)
        .center()
        .radius(COVER_RADIUS)
        .clip_corners([COVER_RADIUS; 4])
        .motion(Spring::NONE)
        .fill(palette.icon_surface.into())
        .box_shadow(shadow_layer(
            COVER_SHADOW_OFFSET_Y,
            COVER_SHADOW_BLUR,
            0.0,
            palette.shadow.into(),
        ));
    match cover {
        Some(image) => frame.child(
            row()
                .w_full()
                .h_full()
                .radius(COVER_RADIUS)
                .motion(Spring::NONE)
                .pixels_fit(image.pixels(), SurfaceFit::Fill),
        ),
        None => frame.child(
            icon(IconName::Album.icon(), PLACEHOLDER_ICON_SIZE).color(palette.muted_text.into()),
        ),
    }
}

fn render_progress(player: &Player, palette: &Palette, scale: f32) -> El {
    let slider = SliderRange::new(0.0, 1.0, Some(super::view::PROGRESS_STEP)).map(|range| {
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
    let time = |label: &str| {
        text(label)
            .font(gpui_text_style(TIME_SIZE, NORMAL, scale))
            .font_features(TABULAR_FEATURES)
            .color(palette.muted_text.into())
    };
    let elapsed = player.elapsed.get();
    let remaining = player.remaining.get();
    col()
        .pt(PROGRESS_TOP)
        .w_full()
        .transition(Transition::none())
        .child(el().w_full().children(slider))
        .child(
            row()
                .w_full()
                .justify_between()
                .child(time(&elapsed).live_text(&player.elapsed))
                .child(time(&remaining).live_text(&player.remaining)),
        )
}

fn render_volume(shell: &Shell, player: &Player, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    let slider = SliderRange::new(0.0, f32::from(super::volume::MAX_VOLUME_PERCENT), Some(1.0))
        .map(|range| {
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
    row()
        .pt(VOLUME_TOP)
        .w_full()
        .items_center()
        .gap(VOLUME_GAP)
        .transition(Transition::none())
        .child(icon(IconName::Volume.icon(), VOLUME_ICON_SIZE).color(palette.muted_text.into()))
        .child(el().grow(1.0).min_w(0.0).children(slider))
        .children(shell.render_playback_output(theme, scale))
}

#[cfg(test)]
mod tests;
