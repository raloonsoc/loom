use std::cmp::Ordering;

use rune::{Cursor, El, Orientation, Phase, Spring, Tx, el, row};

use crate::Palette;

const LINE_HIT_HEIGHT: f32 = 16.0;
const LINE_HEIGHT: f32 = 3.0;
const LINE_RADIUS: f32 = LINE_HEIGHT / 2.0;
const CONTINUOUS_STEPS: f32 = 100.0;
const FILL_KEY: &str = "line-fill";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliderRange {
    min: f32,
    max: f32,
    step: Option<f32>,
}

impl SliderRange {
    #[must_use]
    pub fn new(min: f32, max: f32, step: Option<f32>) -> Option<Self> {
        (min.is_finite()
            && max.is_finite()
            && max > min
            && (max - min).is_finite()
            && step.is_none_or(|step| step.is_finite() && step > 0.0))
        .then_some(Self { min, max, step })
    }

    fn width(self) -> f32 {
        self.max - self.min
    }

    fn step(self) -> f32 {
        self.step.unwrap_or_else(|| self.width() / CONTINUOUS_STEPS)
    }

    fn snap(self, target: f32) -> f32 {
        let target = target.clamp(self.min, self.max);
        self.step.map_or(target, |step| {
            let count = ((target - self.min) / step).round();
            (self.min + count * step).clamp(self.min, self.max)
        })
    }

    #[expect(clippy::cast_possible_truncation)]
    fn accessible_target(self, target: f64) -> f32 {
        self.snap(target.clamp(f64::from(self.min), f64::from(self.max)) as f32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineSliderEvent {
    Change(f32),
    Release(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineSlider {
    pub range: SliderRange,
    pub value: f32,
    pub disabled: bool,
}

impl LineSlider {
    #[must_use]
    pub fn render<S: 'static>(
        self,
        key: impl Into<String>,
        label: impl Into<String>,
        palette: &Palette,
        on_event: impl Fn(&mut S, LineSliderEvent, &mut Tx) + Clone + 'static,
    ) -> El {
        let range = self.range;
        let current = if self.value.is_finite() {
            self.value.clamp(range.min, range.max)
        } else {
            range.min
        };
        let fraction = (current - range.min) / range.width();
        let slider = row()
            .key(key.into())
            .role("slider")
            .label(label)
            .orientation(Orientation::Horizontal)
            .range_value(
                f64::from(current),
                f64::from(range.min),
                f64::from(range.max),
            )
            .range_step(f64::from(range.step()))
            .focusable(!self.disabled)
            .disabled(self.disabled)
            .w_full()
            .h(LINE_HIT_HEIGHT)
            .items_center()
            .cursor(Cursor::Pointer)
            .instant_changes()
            .motion(Spring::NONE)
            .child(
                row()
                    .w_full()
                    .h(LINE_HEIGHT)
                    .radius(LINE_RADIUS)
                    .fill(palette.line_track.into())
                    .child(
                        el().key(FILL_KEY)
                            .w_frac(fraction)
                            .h_full()
                            .radius(LINE_RADIUS)
                            .fill(palette.accent.into()),
                    ),
            );
        if self.disabled {
            return slider;
        }

        let drag_event = on_event.clone();
        let step_event = on_event.clone();
        let limit_event = on_event.clone();
        slider
            .touch_drags_at_once()
            .on_drag(move |state, drag, tx| {
                if drag.cancelled() || drag.phase == Phase::Up {
                    if drag.data_xy[0] > 0.0 {
                        drag_event(state, LineSliderEvent::Release(drag.data), tx);
                    }
                    return;
                }
                if !drag.x.is_finite() || drag.w <= 0.0 {
                    return;
                }
                let fraction = (drag.x / drag.w).clamp(0.0, 1.0);
                let fraction = if drag.rtl { 1.0 - fraction } else { fraction };
                let value = range.snap(range.width().mul_add(fraction, range.min));
                drag.data = value;
                drag.data_xy[0] = 1.0;
                drag_event(state, LineSliderEvent::Change(value), tx);
            })
            .on_step(move |state, count, tx| {
                let count = f32::from(i16::try_from(count).unwrap_or_default());
                let value = range.snap(range.step().mul_add(count, current));
                complete(state, current, value, tx, &step_event);
            })
            .on_step_limit(move |state, end, tx| {
                let value = range.snap(if end { range.max } else { range.min });
                complete(state, current, value, tx, &limit_event);
            })
            .on_set_value(move |state, target, tx| {
                if target.is_finite() {
                    complete(
                        state,
                        current,
                        range.accessible_target(target),
                        tx,
                        &on_event,
                    );
                }
            })
    }
}

fn complete<S>(
    state: &mut S,
    previous: f32,
    value: f32,
    tx: &mut Tx,
    on_event: &impl Fn(&mut S, LineSliderEvent, &mut Tx),
) {
    if value.partial_cmp(&previous) != Some(Ordering::Equal) {
        on_event(state, LineSliderEvent::Change(value), tx);
        on_event(state, LineSliderEvent::Release(value), tx);
    }
}
