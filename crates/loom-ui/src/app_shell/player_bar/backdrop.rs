use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, BoxShadow, Context, InteractiveElement, IntoElement, ParentElement, Rgba, Styled,
    Task, TestSupportExt, div, ease_out_quint, point, px, relative,
};
use loom_domain::{CoverArtId, PlaybackState};

use super::PlayerBar;
use crate::app_shell::cover_cache::CoverColors;
use crate::app_shell::immersive::Immersion;
use crate::theme::{backdrop_tone, palette};

pub(in crate::app_shell) const BACKDROP_ID: &str = "now-playing-backdrop";
const FADED_ID: &str = "now-playing-backdrop-faded";
pub(in crate::app_shell) const DRIFT_ID: &str = "now-playing-backdrop-drift";
const FADE_IN: Duration = Duration::from_millis(900);
const DRIFT_PERIOD: Duration = Duration::from_secs(36);
const DRIFT_FRAME: Duration = Duration::from_millis(66);
const FIELD_SIZE: f32 = 0.7;
const FIELD_BLUR: f32 = 260.0;
const FIELD_SPREAD: f32 = 40.0;
const DRIFT_REACH: f32 = 0.08;
const FIELD_ANCHORS: [(f32, f32); 3] = [(-0.2, -0.25), (0.5, -0.1), (0.15, 0.5)];
const FIELD_PHASES: [f32; 3] = [0.0, 1.0 / 3.0, 2.0 / 3.0];

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Shade {
    pub(super) cover: CoverArtId,
    colors: CoverColors,
}

#[derive(Default)]
pub(super) struct Backdrop {
    pub(super) shade: Option<Shade>,
    faded: Option<Shade>,
    since: Option<Instant>,
    drift: Drift,
    tick: Option<Task<()>>,
}

impl Backdrop {
    fn fade_in(&self, now: Instant) -> f32 {
        match (&self.faded, self.since) {
            (Some(_), Some(since)) => {
                let elapsed = now.saturating_duration_since(since);
                ease_out_quint()((elapsed.as_secs_f32() / FADE_IN.as_secs_f32()).min(1.0))
            }
            _ => 1.0,
        }
    }

    pub(super) fn fading(&self, now: Instant) -> bool {
        self.fade_in(now) < 1.0
    }

    fn settle(&mut self, now: Instant) {
        if !self.fading(now) {
            self.faded = None;
        }
    }

    fn show(&mut self, shade: Option<Shade>, now: Instant) {
        if self.shade == shade {
            return;
        }
        self.faded = shade.as_ref().and(self.shade.take());
        self.shade = shade;
        self.since = Some(now);
    }
}

#[derive(Debug, Default, Clone, Copy)]
struct Drift {
    banked: Duration,
    since: Option<Instant>,
}

impl Drift {
    fn at(self, now: Instant) -> Duration {
        self.banked
            + self
                .since
                .map_or(Duration::ZERO, |since| now.saturating_duration_since(since))
    }

    fn run(&mut self, running: bool, now: Instant) {
        match (running, self.since) {
            (true, None) => self.since = Some(now),
            (false, Some(_)) => {
                self.banked = self.at(now);
                self.since = None;
            }
            _ => {}
        }
    }

    fn turn(self, now: Instant) -> f32 {
        let into = self.at(now).as_nanos() % DRIFT_PERIOD.as_nanos();
        u64::try_from(into).map_or(0.0, |nanos| {
            Duration::from_nanos(nanos).div_duration_f32(DRIFT_PERIOD)
        })
    }
}

struct Field {
    index: usize,
    color: Rgba,
    anchor: (f32, f32),
    phase: f32,
}

impl Field {
    fn render(self, turn: Option<f32>) -> AnyElement {
        let (left, top) = self.anchor;
        let (left, top) = turn.map_or((left, top), |turn| {
            let angle = (turn + self.phase) * TAU;
            (
                left + DRIFT_REACH * angle.sin(),
                top + DRIFT_REACH * angle.cos(),
            )
        });
        div()
            .id((DRIFT_ID, self.index))
            .test_support()
            .absolute()
            .left(relative(left))
            .top(relative(top))
            .w(relative(FIELD_SIZE))
            .h(relative(FIELD_SIZE))
            .rounded_full()
            .shadow(vec![BoxShadow {
                color: self.color.into(),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(FIELD_BLUR),
                spread_radius: px(FIELD_SPREAD),
                inset: false,
            }])
            .into_any_element()
    }
}

impl PlayerBar {
    pub(super) fn follow_cover(&mut self, now: Instant, cx: &mut Context<Self>) {
        let Some(cover) = self.current().and_then(|track| track.cover_art.clone()) else {
            self.backdrop.show(None, now);
            return;
        };
        if self
            .backdrop
            .shade
            .as_ref()
            .is_some_and(|shade| shade.cover == cover)
        {
            self.backdrop.settle(now);
            return;
        }
        let Some(colors) = self
            .covers
            .update(cx, |covers, cx| covers.colors(&cover, cx))
        else {
            return;
        };
        let shade = (!colors.is_empty()).then_some(Shade { cover, colors });
        self.backdrop.show(shade, now);
    }

    pub(super) fn keep_drifting(&mut self, level: f32, now: Instant, cx: &mut Context<Self>) {
        let running = level > 0.0 && self.state == PlaybackState::Playing && !cx.reduce_motion();
        self.backdrop.drift.run(running, now);
        if !running || self.backdrop.tick.is_some() {
            return;
        }
        self.backdrop.tick = Some(cx.spawn(async move |bar, cx| {
            cx.background_executor().timer(DRIFT_FRAME).await;
            let ticked = bar.update(cx, |bar, cx| {
                bar.backdrop.tick = None;
                cx.notify();
            });
            if ticked.is_err() {
                tracing::debug!("the player bar closed while the backdrop drifted");
            }
        }));
    }

    pub(in crate::app_shell) fn render_window_backdrop(
        &self,
        immersion: Immersion,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if immersion.level() <= 0.0 {
            return None;
        }
        let shade = self.backdrop.shade.as_ref()?;
        let now = cx.background_executor().now();
        let turn = (!cx.reduce_motion()).then(|| self.backdrop.drift.turn(now));
        let faded = self
            .backdrop
            .faded
            .as_ref()
            .map(|faded| Self::render_shade(FADED_ID, faded, 1.0, turn, cx));
        Some(
            div()
                .absolute()
                .inset_0()
                .opacity(immersion.level())
                .children(faded)
                .child(Self::render_shade(
                    BACKDROP_ID,
                    shade,
                    self.backdrop.fade_in(now),
                    turn,
                    cx,
                ))
                .into_any_element(),
        )
    }

    fn render_shade(
        id: &'static str,
        shade: &Shade,
        opacity: f32,
        turn: Option<f32>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = palette(cx);
        let tone = |index: usize| {
            shade
                .colors
                .get(index % shade.colors.len())
                .map_or(theme.sheet_surface, |&color| backdrop_tone(color, theme))
        };
        let fields = FIELD_ANCHORS.into_iter().zip(FIELD_PHASES).enumerate().map(
            |(index, (anchor, phase))| {
                Field {
                    index,
                    color: tone(index),
                    anchor,
                    phase,
                }
                .render(turn)
            },
        );
        div()
            .id(id)
            .test_support()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .opacity(opacity)
            .bg(tone(0))
            .children(fields)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui_kit as gpui;

    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{
        AnyWindowHandle, AppContext, Bounds, ElementId, Entity, Pixels, TestAppContext,
    };
    use loom_domain::{PlaybackEvent, PlaybackState, TrackId};

    use super::*;
    use crate::app_shell::library::PAGE_LAYER_ID;
    use crate::app_shell::player_bar::side_panel::LYRICS_TAB_ID;
    use crate::app_shell::player_bar::tests::{FIRST_TRACK, deliver, start_first_track_from};
    use crate::app_shell::player_bar::{EXPAND_ID, SHEET_SLIDE};
    use crate::app_shell::sidebar::{LibraryView, SIDEBAR_ID};
    use crate::app_shell::test_support::{FakeConnector, FakeLibrary, OpenedAlbum, click};

    const SECOND_TRACK: &str = "album-0-track-1";
    const SETTLE_FRAMES: usize = 4;
    const FIRST_FIELD: usize = 0;
    const FRAME: Duration = Duration::from_micros(16_667);
    const FRAMES_IN_A_SECOND: usize = 60;
    const MOST_DRIFT_REDRAWS: usize = 16;

    fn redraws_in_a_second(
        cx: &mut TestAppContext,
        opened: &OpenedAlbum,
        bar: &Entity<PlayerBar>,
    ) -> usize {
        let notified = Rc::new(Cell::new(false));
        let watches = cx.update(|cx| {
            let shell = Rc::clone(&notified);
            let player = Rc::clone(&notified);
            [
                cx.observe(&opened.shell, move |_, _| shell.set(true)),
                cx.observe(bar, move |_, _| player.set(true)),
            ]
        });
        let redraws = (0..FRAMES_IN_A_SECOND)
            .filter(|_| {
                notified.set(false);
                cx.executor().advance_clock(FRAME);
                cx.run_until_parked();
                let frame = cx.update_window(opened.window, |_, window, cx| {
                    window.simulate_next_frame(cx);
                    window.render_frame(cx);
                });
                frame.is_ok() && notified.get()
            })
            .count();
        drop(watches);
        redraws
    }

    fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
        for _ in 0..SETTLE_FRAMES {
            if cx
                .update_window(window, |_, window, cx| window.render_frame(cx))
                .is_err()
            {
                return;
            }
            cx.run_until_parked();
        }
    }

    fn shows(cx: &mut TestAppContext, window: AnyWindowHandle, id: impl Into<ElementId>) -> bool {
        let id = id.into();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(id).is_some()
        })
        .unwrap_or(false)
    }

    fn visible(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) -> bool {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(id).is_some_and(|element| element.visible())
        })
        .unwrap_or(false)
    }

    fn expanded(cx: &mut TestAppContext) -> Option<(OpenedAlbum, Entity<PlayerBar>)> {
        expanded_over(cx, LibraryView::Albums)
    }

    fn expanded_over(
        cx: &mut TestAppContext,
        view: LibraryView,
    ) -> Option<(OpenedAlbum, Entity<PlayerBar>)> {
        let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_track_covers()));
        let (opened, bar) = start_first_track_from(cx, connector)?;
        if view != LibraryView::Albums {
            click(cx, opened.window, view.entry_id())?;
        }
        click(cx, opened.window, EXPAND_ID)?;
        settle(cx, opened.window);
        cx.executor().advance_clock(SHEET_SLIDE);
        settle(cx, opened.window);
        Some((opened, bar))
    }

    fn backdrop_cover(bar: &Entity<PlayerBar>, cx: &mut TestAppContext) -> Option<CoverArtId> {
        bar.update(cx, PlayerBar::update_immersion);
        cx.read(|cx| {
            bar.read(cx)
                .backdrop
                .shade
                .as_ref()
                .map(|shade| shade.cover.clone())
        })
    }

    fn cover_of(track: &str) -> Option<CoverArtId> {
        FakeLibrary::track_cover(&TrackId::try_from(track).ok()?).ok()
    }

    #[gpui::test]
    fn the_backdrop_follows_the_playing_track_s_cover(cx: &mut TestAppContext) {
        let sheet = expanded(cx);
        assert!(sheet.is_some(), "the sheet opens");
        let Some((opened, bar)) = sheet else { return };
        assert!(shows(cx, opened.window, BACKDROP_ID));
        assert_eq!(backdrop_cover(&bar, cx), cover_of(FIRST_TRACK));

        let started = TrackId::try_from(SECOND_TRACK).map(PlaybackEvent::TrackStarted);
        deliver(&opened, cx, started.into_iter().collect());
        settle(cx, opened.window);

        assert_eq!(backdrop_cover(&bar, cx), cover_of(SECOND_TRACK));
    }

    fn bounds_of(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        id: impl Into<ElementId>,
    ) -> Option<Bounds<Pixels>> {
        let id = id.into();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(id).map(|element| element.bounds())
        })
        .ok()
        .flatten()
    }

    #[gpui::test]
    fn the_backdrop_fills_the_window_behind_the_sidebar(cx: &mut TestAppContext) {
        let sheet = expanded(cx);
        assert!(sheet.is_some(), "the sheet opens");
        let Some((opened, bar)) = sheet else { return };

        let backdrop = bounds_of(cx, opened.window, BACKDROP_ID);
        let sidebar = bounds_of(cx, opened.window, SIDEBAR_ID);
        let level = cx.read(|cx| bar.read(cx).immersion.level());

        assert!(
            (level - 1.0).abs() < f32::EPSILON,
            "the chrome turns translucent"
        );
        assert!(
            backdrop
                .zip(sidebar)
                .is_some_and(|(backdrop, sidebar)| backdrop.contains(&sidebar.center())),
            "{backdrop:?} covers {sidebar:?}"
        );
        assert!(
            !visible(cx, opened.window, PAGE_LAYER_ID),
            "the page under the sheet stops painting"
        );
    }

    #[gpui::test]
    fn the_backdrop_drifts_only_while_motion_is_allowed(cx: &mut TestAppContext) {
        let sheet = expanded(cx);
        assert!(sheet.is_some(), "the sheet opens");
        let Some((opened, bar)) = sheet else { return };
        let field = (DRIFT_ID, FIRST_FIELD);
        let start = bounds_of(cx, opened.window, field);
        redraws_in_a_second(cx, &opened, &bar);
        let drifted = bounds_of(cx, opened.window, field);

        cx.update(|cx| cx.set_reduce_motion(true));
        let still = bounds_of(cx, opened.window, field);
        redraws_in_a_second(cx, &opened, &bar);

        assert!(start.is_some());
        assert_ne!(drifted, start, "the field drifts");
        assert_eq!(bounds_of(cx, opened.window, field), still);
    }

    #[gpui::test]
    fn the_backdrop_stays_while_the_next_cover_s_colours_load(cx: &mut TestAppContext) {
        let sheet = expanded(cx);
        assert!(sheet.is_some(), "the sheet opens");
        let Some((opened, bar)) = sheet else { return };
        let second = TrackId::try_from(SECOND_TRACK);
        assert!(second.is_ok());
        let Ok(second) = second else { return };

        let received = cx.update_window(opened.window, |_, window, cx| {
            bar.update(cx, |bar, cx| {
                bar.receive(PlaybackEvent::TrackStarted(second), window, cx);
            });
        });
        let immersion = bar.update(cx, PlayerBar::update_immersion);

        assert!(received.is_ok(), "the window is open");
        assert!(immersion.backdrop, "the previous colours stay on screen");
    }

    #[gpui::test]
    fn the_drift_redraws_the_window_sparingly_and_never_in_pause(cx: &mut TestAppContext) {
        let sheet = expanded_over(cx, LibraryView::Home);
        assert!(sheet.is_some(), "the sheet opens");
        let Some((opened, bar)) = sheet else { return };
        assert!(click(cx, opened.window, LYRICS_TAB_ID).is_some());
        settle(cx, opened.window);
        redraws_in_a_second(cx, &opened, &bar);

        let playing = redraws_in_a_second(cx, &opened, &bar);
        let paused = PlaybackEvent::StateChanged(PlaybackState::Paused);
        deliver(&opened, cx, vec![paused]);
        redraws_in_a_second(cx, &opened, &bar);
        let in_pause = redraws_in_a_second(cx, &opened, &bar);

        assert!(
            playing > 0 && playing <= MOST_DRIFT_REDRAWS,
            "{playing} redraws per second while playing, {in_pause} in pause"
        );
        assert_eq!(in_pause, 0, "{in_pause} redraws per second in pause");
    }
}
