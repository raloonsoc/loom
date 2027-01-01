use std::cell::RefCell;
use std::mem;
use std::ops::ControlFlow;
use std::time::{Duration, SystemTime};

use loom_domain::CoverArtId;
use rune::{Anim, Cx, El, Pixels, Spring, Transition, el};

mod glow;
mod picture;

use self::glow::Glow;
use self::picture::{Picture, Tones};
use super::Player;
use crate::background::{Background, Change, Task};
use crate::shell::library::PageId;
use crate::shell::{Shell, immersive::Immersion};
use crate::theme::ActiveTheme;
use crate::visual::easing::EASE_OUT_QUINT;
use crate::{CoverCache, CoverColors, CoverTint};

pub(in crate::shell) const BACKDROP_KEY: &str = "now-playing-backdrop";
const FADED_KEY: &str = "now-playing-backdrop-faded";
pub(in crate::shell) const DRIFT_TASK: &str = "loom-now-playing-drift";
pub(in crate::shell) const FADE_IN: Duration = Duration::from_millis(900);
const DRIFT_PERIOD: Duration = Duration::from_secs(30);
pub(in crate::shell) const DRIFT_FRAME: Duration = Duration::from_millis(66);

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Shade {
    cover: CoverArtId,
    colors: CoverColors,
}

struct State {
    shade: Option<Shade>,
    faded: Option<Shade>,
    since: Option<SystemTime>,
    drift: Drift,
    tick: Option<Task>,
    current: Picture,
    leaving: Picture,
}

pub(in crate::shell) struct Backdrop {
    owner: PageId,
    background: Background<Shell>,
    state: RefCell<State>,
    glow: Glow,
}

#[derive(Debug, Default, Clone, Copy)]
struct Drift {
    banked: Duration,
    since: Option<SystemTime>,
}

impl Drift {
    fn at(self, now: SystemTime) -> Duration {
        self.banked
            + self
                .since
                .and_then(|since| now.duration_since(since).ok())
                .unwrap_or_default()
    }

    fn run(&mut self, running: bool, now: SystemTime) {
        match (running, self.since) {
            (true, None) => self.since = Some(now),
            (false, Some(_)) => {
                self.banked = self.at(now);
                self.since = None;
            }
            _ => {}
        }
    }

    fn turn(self, now: SystemTime) -> f32 {
        let into = self.at(now).as_nanos() % DRIFT_PERIOD.as_nanos();
        u64::try_from(into).map_or(0.0, |nanos| {
            Duration::from_nanos(nanos).div_duration_f32(DRIFT_PERIOD)
        })
    }
}

impl Backdrop {
    pub(super) fn new(owner: PageId, background: Background<Shell>) -> Self {
        Self {
            owner,
            background,
            state: RefCell::new(State {
                shade: None,
                faded: None,
                since: None,
                drift: Drift::default(),
                tick: None,
                current: Picture::default(),
                leaving: Picture::default(),
            }),
            glow: Glow::new(),
        }
    }

    fn fade_in(&self, now: SystemTime) -> f32 {
        let state = self.state.borrow();
        match (&state.faded, state.since) {
            (Some(_), Some(since)) => {
                let elapsed = now.duration_since(since).unwrap_or_default();
                EASE_OUT_QUINT.eval((elapsed.as_secs_f32() / FADE_IN.as_secs_f32()).min(1.0))
            }
            _ => 1.0,
        }
    }

    pub(in crate::shell) fn fading(&self, now: SystemTime) -> bool {
        self.fade_in(now) < 1.0
    }

    fn settle(&self, now: SystemTime) {
        if self.fading(now) {
            return;
        }
        self.state.borrow_mut().faded = None;
    }

    fn show(&self, shade: Option<Shade>, now: SystemTime) {
        let mut state = self.state.borrow_mut();
        if state.shade == shade {
            return;
        }
        state.faded = shade.as_ref().and(state.shade.take());
        state.shade = shade;
        let State {
            current, leaving, ..
        } = &mut *state;
        mem::swap(current, leaving);
        state.since = Some(now);
    }

    pub(super) fn follow_cover(
        &self,
        covers: &CoverCache<Shell>,
        cover: Option<&CoverArtId>,
        now: SystemTime,
    ) {
        let Some(cover) = cover else {
            self.show(None, now);
            return;
        };
        if self
            .state
            .borrow()
            .shade
            .as_ref()
            .is_some_and(|shade| &shade.cover == cover)
        {
            self.settle(now);
            return;
        }
        let shade = match covers.tint(cover) {
            CoverTint::Pending => return,
            CoverTint::Missing => None,
            CoverTint::Ready(colors) => Some(Shade {
                cover: cover.clone(),
                colors,
            }),
        };
        self.show(shade, now);
    }

    pub(super) fn shade_cover(&self) -> Option<CoverArtId> {
        self.state
            .borrow()
            .shade
            .as_ref()
            .map(|shade| shade.cover.clone())
    }

    pub(super) fn set_running(&self, running: bool, now: SystemTime) {
        let mut state = self.state.borrow_mut();
        state.drift.run(running, now);
        if !running {
            state.tick = None;
            return;
        }
        if state.tick.is_some() {
            return;
        }
        let owner = self.owner;
        let tick = self
            .background
            .every(DRIFT_TASK, DRIFT_FRAME, move |shell, tx| {
                let Some(player) = shell
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.player.as_mut())
                else {
                    return ControlFlow::Break(Change::Silent);
                };
                player.backdrop.apply_turn(tx.wall_time());
                ControlFlow::Continue(Change::Silent)
            });
        match tick {
            Ok(task) => state.tick = Some(task),
            Err(error) => tracing::warn!(%error, "could not start the drifting backdrop"),
        }
    }

    pub(super) fn apply_turn(&self, now: SystemTime) {
        let mut state = self.state.borrow_mut();
        let turn = state.drift.turn(now);
        state.current.drift(&self.glow, turn);
        if state.faded.is_some() {
            state.leaving.drift(&self.glow, turn);
        }
    }

    #[cfg(test)]
    pub(in crate::shell) fn colors_shown(&self) -> Vec<u8> {
        self.state.borrow().current.pixels.rgba()
    }
}

pub(in crate::shell) fn render(
    player: &Player,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    immersion: Immersion,
) -> Option<El> {
    if immersion.level() <= 0.0 {
        return None;
    }
    let now = cx.wall_time();
    let backdrop = &player.backdrop;
    let backdrop_opacity = backdrop.fade_in(now);
    let mut state = backdrop.state.borrow_mut();
    let State {
        shade,
        faded,
        drift,
        current,
        leaving,
        ..
    } = &mut *state;
    let shade = shade.as_ref()?;
    let turn = (!cx.is_reduced_motion()).then(|| drift.turn(now));
    let faded = faded.as_ref().map(|faded| {
        leaving.show(&backdrop.glow, Tones::of(&faded.colors, theme), turn);
        layer(FADED_KEY, &leaving.pixels, 1.0)
    });
    current.show(&backdrop.glow, Tones::of(&shade.colors, theme), turn);
    let current = layer(BACKDROP_KEY, &current.pixels, backdrop_opacity);
    Some(
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .opacity(immersion.level())
            .opacity_motion(Anim::INSTANT)
            .transition(Transition::none())
            .children(faded)
            .child(current),
    )
}

fn layer(key: &'static str, pixels: &Pixels, opacity: f32) -> El {
    el().key(key)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .opacity(opacity)
        .opacity_motion(Anim::INSTANT)
        .transition(Transition::none())
        .motion(Spring::NONE)
        .pixels(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drift_turn_wraps_over_its_period() {
        let start = SystemTime::UNIX_EPOCH;
        let mut drift = Drift::default();
        drift.run(true, start);
        assert!((drift.turn(start) - 0.0).abs() < f32::EPSILON);
        let half = start + DRIFT_PERIOD / 2;
        assert!((drift.turn(half) - 0.5).abs() < 0.001);
        let full = start + DRIFT_PERIOD;
        assert!(drift.turn(full).abs() < 0.001);
    }

    #[test]
    fn a_stopped_drift_holds_its_turn() {
        let start = SystemTime::UNIX_EPOCH;
        let mut drift = Drift::default();
        drift.run(true, start);
        let stopped_at = start + Duration::from_secs(9);
        drift.run(false, stopped_at);
        let held = drift.turn(stopped_at);

        assert!((drift.turn(stopped_at + Duration::from_secs(10)) - held).abs() < f32::EPSILON);
    }
}
