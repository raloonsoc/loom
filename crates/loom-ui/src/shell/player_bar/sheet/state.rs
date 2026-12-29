use std::time::{Duration, SystemTime};

use loom_domain::PlaybackState;
use rune::{Cx, Tx};

use super::super::{Player, Sheet};
use super::SHEET_SLIDE;
use crate::background::Change;
use crate::shell::Shell;
use crate::shell::immersive::Immersion;
use crate::visual::easing::EASE_OUT_QUINT;
use crate::{ContrastLevel, CoverCache};

const SHEET_CLOSE_TASK: &str = "loom-close-now-playing";
const WAKE_FRAME: Duration = Duration::from_millis(16);

impl Player {
    pub(in crate::shell) fn set_sheet(&mut self, sheet: Sheet, now: SystemTime) {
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
    pub(in crate::shell) fn immersion(&self) -> Immersion {
        self.immersion.get()
    }

    pub(in crate::shell) fn update_immersion(
        &self,
        covers: &CoverCache<Shell>,
        window_active: bool,
        reduced: bool,
        contrast: ContrastLevel,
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
        let eased = EASE_OUT_QUINT.eval(progress);
        let shown = match self.sheet {
            Sheet::Closed => 0.0,
            Sheet::Open => self.sheet_from + (1.0 - self.sheet_from) * eased,
            Sheet::Closing => self.sheet_from * (1.0 - eased),
        };
        let backdrop = !contrast.is_increased() && self.backdrop.shade_cover().is_some();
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

    fn collapse_now_playing_at(&mut self, now: SystemTime) {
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

    pub(in crate::shell) fn seek_to(&mut self, target: Duration) {
        let Some(player) = self.player_mut() else {
            return;
        };
        if player.is_waiting_for_requested() || player.state == loom_domain::PlaybackState::Stopped
        {
            return;
        }
        player.send(loom_audio::Command::Seek(target));
        player.show_position(target);
        self.media_changed();
    }
}
