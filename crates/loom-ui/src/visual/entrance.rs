use std::time::Duration;

use rune::{Anim, Beat, El, LoopSpec, Sequence, Spring, Transition};

use super::easing::EASE_OUT_QUINT;

const ENTRANCE: Duration = Duration::from_millis(180);
const MENU_RISE: f32 = 8.0;
const MENU_BEATS: [Beat; 2] = rise(ENTRANCE, MENU_RISE);

pub(crate) const fn rise(duration: Duration, distance: f32) -> [Beat; 2] {
    [
        Beat::new(0.0).translate(0.0, distance).opacity(0.0),
        Beat::new(duration.as_secs_f64()).easing(EASE_OUT_QUINT),
    ]
}

pub(crate) const fn fade_in(duration: Duration) -> [Beat; 2] {
    rise(duration, 0.0)
}

#[must_use]
pub fn menu_entrance(panel: El) -> El {
    play(panel, &MENU_BEATS)
}

pub(crate) fn entrance(key: impl Into<String>, frame: El, beats: &'static [Beat; 2]) -> El {
    play(frame.key(key.into()), beats)
}

fn play(frame: El, beats: &'static [Beat; 2]) -> El {
    frame
        .motion(Spring::NONE)
        .transition(Transition::none())
        .transition_motion(Anim::INSTANT, Anim::INSTANT)
        .looping(LoopSpec::sequence(Sequence::new(beats)).follow_clock(true))
}
