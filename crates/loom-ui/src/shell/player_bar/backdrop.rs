use std::cell::RefCell;
use std::f32::consts::TAU;
use std::ops::ControlFlow;
use std::time::{Duration, SystemTime};

use loom_domain::CoverArtId;
use rune::{Anim, Cx, El, Live, Shadow, Spring, Transition, Tx, el};

use super::Player;
use crate::background::{Background, Change, Task};
use crate::shell::library::PageId;
use crate::shell::{Shell, immersive::Immersion};
use crate::theme::{ActiveTheme, Palette, Rgba, backdrop_tone};
use crate::visual::easing::EASE_OUT_QUINT;
use crate::{CoverCache, CoverColors, CoverTint, MOST_COLORS};

pub(in crate::shell) const BACKDROP_KEY: &str = "now-playing-backdrop";
const FADED_KEY: &str = "now-playing-backdrop-faded";
pub(in crate::shell) const DRIFT_KEY: &str = "now-playing-backdrop-drift";
pub(in crate::shell) const DRIFT_TASK: &str = "loom-now-playing-drift";
pub(in crate::shell) const FADE_IN: Duration = Duration::from_millis(900);
const DRIFT_PERIOD: Duration = Duration::from_secs(30);
pub(in crate::shell) const DRIFT_FRAME: Duration = Duration::from_millis(66);
const FIELD_SIZE: f32 = 0.7;
const FIELD_BLUR: f32 = 260.0;
const BLUR_PER_SIGMA: f32 = 2.0;
const FIELD_SPREAD: f32 = 40.0;
const DRIFT_REACH: f32 = 0.24;
const FIELD_HALF: f32 = 0.5;
const FIELD_ANCHORS: [(f32, f32); MOST_COLORS] = [(-0.2, -0.25), (0.5, -0.1), (0.15, 0.5)];
const FIELD_LAPS: [[f32; 2]; MOST_COLORS] = [[1.0, 2.0], [2.0, 1.0], [1.0, 1.0]];
const FIELD_PHASES: [f32; MOST_COLORS] = [0.0, 1.0 / 3.0, 2.0 / 3.0];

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
    size: [f32; 2],
}

pub(in crate::shell) struct Backdrop {
    owner: PageId,
    background: Background<Shell>,
    state: RefCell<State>,
    offsets: [Live<[f32; 2]>; MOST_COLORS],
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
                size: [0.0; 2],
            }),
            offsets: std::array::from_fn(|_| Live::new([0.0, 0.0])),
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
                player.backdrop.advance_drift(tx.wall_time());
                ControlFlow::Continue(Change::Silent)
            });
        match tick {
            Ok(task) => state.tick = Some(task),
            Err(error) => tracing::warn!(%error, "could not start the drifting backdrop"),
        }
    }

    fn advance_drift(&self, now: SystemTime) {
        let state = self.state.borrow();
        let turn = state.drift.turn(now);
        self.write_offsets(turn, state.size);
    }

    pub(super) fn apply_turn(&self, now: SystemTime) {
        let state = self.state.borrow();
        let turn = state.drift.turn(now);
        self.write_offsets(turn, state.size);
    }

    fn write_offsets(&self, turn: f32, [width, height]: [f32; 2]) {
        for (index, offset) in offsets(turn, width, height).into_iter().enumerate() {
            if let Some(live) = self.offsets.get(index) {
                live.set(offset);
            }
        }
    }

    pub(super) fn locate(&self, width: f32, height: f32, now: SystemTime) {
        if !width.is_finite() || !height.is_finite() {
            return;
        }
        {
            let mut state = self.state.borrow_mut();
            let same = state
                .size
                .into_iter()
                .zip([width, height])
                .all(|(current, next)| (current - next).abs() <= f32::EPSILON);
            if same {
                return;
            }
            state.size = [width, height];
        }
        self.apply_turn(now);
    }
}

fn offsets(turn: f32, width: f32, height: f32) -> [[f32; 2]; MOST_COLORS] {
    let reach_x = DRIFT_REACH * width;
    let reach_y = DRIFT_REACH * height;
    std::array::from_fn(|index| {
        let [across, down] =
            FIELD_LAPS[index].map(|laps| (turn * laps + FIELD_PHASES[index]) * TAU);
        [reach_x * across.sin(), reach_y * down.cos()]
    })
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
    let reduced = cx.is_reduced_motion();
    let backdrop = &player.backdrop;
    let state = backdrop.state.borrow();
    let shade = state.shade.as_ref()?;
    let turn = (!reduced).then(|| state.drift.turn(now));
    let faded = state
        .faded
        .as_ref()
        .map(|faded| render_shade(FADED_KEY, faded, 1.0, turn, backdrop, theme, cx));
    let current = render_shade(
        BACKDROP_KEY,
        shade,
        backdrop.fade_in(now),
        turn,
        backdrop,
        theme,
        cx,
    );
    Some(
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .opacity(immersion.level())
            .opacity_motion(Anim::INSTANT)
            .transition(Transition::none())
            .on_layout_tx(|shell: &mut Shell, [_, _, width, height], tx: &mut Tx| {
                if let Some(player) = shell
                    .browser_mut()
                    .and_then(|browser| browser.player.as_mut())
                {
                    player.backdrop.locate(width, height, tx.wall_time());
                }
                tx.live_only();
            })
            .children(faded)
            .child(current),
    )
}

fn render_shade(
    key: &'static str,
    shade: &Shade,
    opacity: f32,
    turn: Option<f32>,
    backdrop: &Backdrop,
    theme: &ActiveTheme,
    cx: &Cx<Shell>,
) -> El {
    let palette = &theme.palette;
    let (width, height) = cx.window_size();
    let radius = FIELD_SIZE * width.min(height) * FIELD_HALF;
    let fields = FIELD_ANCHORS
        .into_iter()
        .zip(FIELD_PHASES)
        .zip(shade.colors.iter().cycle())
        .enumerate()
        .map(|(index, ((anchor, _phase), color))| {
            field(index, anchor, color, turn, radius, backdrop, palette)
        });
    el().key(key)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .opacity(opacity)
        .opacity_motion(Anim::INSTANT)
        .transition(Transition::none())
        .clip_corners([0.0; 4])
        .fill(backdrop_tone(shade.colors.primary(), palette).into())
        .motion(Spring::NONE)
        .children(fields)
}

fn field(
    index: usize,
    anchor: (f32, f32),
    color: Rgba,
    turn: Option<f32>,
    radius: f32,
    backdrop: &Backdrop,
    palette: &Palette,
) -> El {
    let field = el()
        .key(format!("{DRIFT_KEY}-{index}"))
        .absolute_frac(anchor.0, anchor.1)
        .w_frac(FIELD_SIZE)
        .h_frac(FIELD_SIZE)
        .radius(radius)
        .motion(Spring::NONE)
        .transition(Transition::none())
        .box_shadow(Shadow {
            x: 0.0,
            y: 0.0,
            blur: FIELD_BLUR * BLUR_PER_SIGMA,
            spread: FIELD_SPREAD,
            color: backdrop_tone(color, palette).into(),
            inset: false,
        });
    match (turn, backdrop.offsets.get(index)) {
        (Some(_), Some(offset)) => field.live_offset(offset),
        _ => field,
    }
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

    #[test]
    fn every_field_travels_a_fifth_of_the_window_in_each_direction() {
        let (width, height) = (1_000.0, 500.0);
        let steps: Vec<_> = (0_u8..100)
            .map(|step| offsets(f32::from(step) / 100.0, width, height))
            .collect();

        for index in 0..MOST_COLORS {
            for (axis, size) in [width, height].into_iter().enumerate() {
                let along = steps.iter().map(|fields| fields[index][axis]);
                let (least, most) = along.fold((0.0_f32, 0.0_f32), |(least, most), offset| {
                    (least.min(offset), most.max(offset))
                });

                assert!(most >= size / 5.0, "field {index} axis {axis}: {most}");
                assert!(least <= -size / 5.0, "field {index} axis {axis}: {least}");
            }
        }
    }

    #[test]
    fn the_drift_starts_over_without_a_jump() {
        let (start, end) = (offsets(0.0, 1_000.0, 500.0), offsets(1.0, 1_000.0, 500.0));

        for (start, end) in start.into_iter().flatten().zip(end.into_iter().flatten()) {
            assert!((start - end).abs() < 0.01, "{start} then {end}");
        }
    }
}
