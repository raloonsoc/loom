use std::borrow::Cow;
use std::cell::RefCell;
use std::time::{Duration, SystemTime};

use loom_domain::PlaybackState;
use rune::{Cx, Easing, El, LoopSpec, Spring, TextStyle, Transition, el, row, text};

use crate::Rgba;

const MARQUEE_GAP: f32 = 40.0;
const MARQUEE_PIXELS_PER_SECOND: f32 = 28.0;
const MARQUEE_PAUSE: Duration = Duration::from_secs(2);
const MARQUEE_FPS: f32 = 30.0;
const LINE_BREAKS: [char; 2] = ['\r', '\n'];
const LINE_BREAK_REPLACEMENT: &str = " ";
const STRIP_KEY: &str = "title-strip";

pub struct Marquee {
    key: String,
    cycle: RefCell<Option<Cycle>>,
}

struct Cycle {
    title: String,
    style: TextStyle,
    finish: SystemTime,
    generation: u64,
}

impl Marquee {
    #[must_use]
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            cycle: RefCell::new(None),
        }
    }

    #[must_use]
    pub fn render<S: 'static>(
        &self,
        title: &str,
        style: TextStyle,
        color: Rgba,
        playback: PlaybackState,
        cx: &Cx<S>,
    ) -> El {
        let title = if title.contains(LINE_BREAKS) {
            Cow::Owned(title.replace(LINE_BREAKS, LINE_BREAK_REPLACEMENT))
        } else {
            Cow::Borrowed(title)
        };
        let label = || text(title.as_ref()).font(style).color(color.into());
        let frame = el()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .clip_x()
            .motion(Spring::NONE);
        if playback == PlaybackState::Playing
            && cx.window_focused()
            && !cx.is_reduced_motion()
            && let Some([width, _]) = cx.layout_size(&self.key)
            && width > 0.0
        {
            let (text_width, _) = rune::text::measure(&title, &[], style, None);
            if text_width > width {
                let travel = text_width + MARQUEE_GAP;
                let seconds = f64::from(travel) / f64::from(MARQUEE_PIXELS_PER_SECOND);
                let mut slide = LoopSpec::slide(seconds, [0.0; 2], [-1.0, 0.0])
                    .easing(Easing::LINEAR)
                    .fps(MARQUEE_FPS)
                    .follow_clock(true);
                slide.delay = MARQUEE_PAUSE.as_secs_f64();

                let now = cx.wall_time();
                let mut cycle = self.cycle.borrow_mut();
                let cycle = match cycle.as_ref() {
                    Some(current)
                        if current.finish > now
                            && current.title == title
                            && current.style == style =>
                    {
                        current
                    }
                    previous => {
                        let next = Cycle::next(previous, now, &title, style, seconds);
                        cycle.insert(next)
                    }
                };
                cx.wake_at_wall_time(cycle.finish);
                return frame.child(
                    el().key(cycle.generation.to_string())
                        .transition(Transition::none())
                        .child(
                            row()
                                .key(STRIP_KEY)
                                .w(travel)
                                .gap(MARQUEE_GAP)
                                .looping(slide)
                                .loop_times(1)
                                .child(label().w(text_width))
                                .child(label().w(text_width).a11y_hidden()),
                        ),
                );
            }
        }
        self.cycle.replace(None);
        frame.child(label().w_full().truncate())
    }
}

impl Cycle {
    fn next(
        previous: Option<&Self>,
        now: SystemTime,
        title: &str,
        style: TextStyle,
        seconds: f64,
    ) -> Self {
        Self {
            title: title.to_owned(),
            style,
            finish: now + MARQUEE_PAUSE + Duration::from_secs_f64(seconds),
            generation: previous.map_or(0, |cycle| cycle.generation.wrapping_add(1)),
        }
    }
}
