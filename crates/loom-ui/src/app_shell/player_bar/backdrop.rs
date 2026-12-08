use std::f32::consts::TAU;
use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt, AnyElement, BoxShadow, Context, ElementId, InteractiveElement,
    IntoElement, ParentElement, Rgba, Styled, TestSupportExt, div, ease_out_quint, point, px,
    relative,
};
use loom_domain::CoverArtId;

use super::PlayerBar;
use crate::app_shell::cover_cache::CoverColors;
use crate::app_shell::immersive::Immersion;
use crate::theme::{backdrop_tone, palette};

pub(in crate::app_shell) const BACKDROP_ID: &str = "now-playing-backdrop";
pub(in crate::app_shell) const DRIFT_ID: &str = "now-playing-backdrop-drift";
const FADE_ID: &str = "now-playing-backdrop-fade";
const FADE_IN: Duration = Duration::from_millis(900);
const DRIFT_PERIOD: Duration = Duration::from_secs(36);
const FIELD_SIZE: f32 = 0.7;
const FIELD_BLUR: f32 = 260.0;
const FIELD_SPREAD: f32 = 40.0;
const DRIFT_REACH: f32 = 0.08;
const FIELD_ANCHORS: [(f32, f32); 3] = [(-0.2, -0.25), (0.5, -0.1), (0.15, 0.5)];
const FIELD_PHASES: [f32; 3] = [0.0, 1.0 / 3.0, 2.0 / 3.0];

struct Field {
    index: usize,
    color: Rgba,
    anchor: (f32, f32),
    phase: f32,
}

impl Field {
    fn render(self, drifting: bool) -> AnyElement {
        let (left, top) = self.anchor;
        let field = div()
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
            }]);
        if !drifting {
            return field.into_any_element();
        }
        let phase = self.phase;
        field
            .id((DRIFT_ID, self.index))
            .test_support()
            .with_animation(
                (DRIFT_ID, self.index),
                Animation::new(DRIFT_PERIOD).repeat(),
                move |field, progress| {
                    let turn = (progress + phase) * TAU;
                    field
                        .left(relative(left + DRIFT_REACH * turn.sin()))
                        .top(relative(top + DRIFT_REACH * turn.cos()))
                },
            )
            .into_any_element()
    }
}

impl PlayerBar {
    pub(in crate::app_shell) fn render_window_backdrop(
        &self,
        immersion: Immersion,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if immersion.level() <= 0.0 {
            return None;
        }
        let (cover, colors) = self.backdrop(cx)?;
        Some(
            div()
                .absolute()
                .inset_0()
                .opacity(immersion.level())
                .child(Self::render_backdrop(&cover, &colors, cx))
                .into_any_element(),
        )
    }

    pub(super) fn backdrop(&self, cx: &mut Context<Self>) -> Option<(CoverArtId, CoverColors)> {
        let cover = self.current()?.cover_art.clone()?;
        let colors = self
            .covers
            .update(cx, |covers, cx| covers.colors(&cover, cx))?;
        (!colors.is_empty()).then_some((cover, colors))
    }

    pub(super) fn render_backdrop(
        cover: &CoverArtId,
        colors: &CoverColors,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = palette(cx);
        let tones: Vec<Rgba> = colors
            .iter()
            .map(|&color| backdrop_tone(color, theme))
            .collect();
        let base = tones.first().copied().unwrap_or(theme.sheet_surface);
        let drifting = !cx.reduce_motion();
        let fields = FIELD_ANCHORS
            .into_iter()
            .zip(FIELD_PHASES)
            .enumerate()
            .zip(tones.iter().cycle())
            .map(|((index, (anchor, phase)), &color)| {
                Field {
                    index,
                    color,
                    anchor,
                    phase,
                }
                .render(drifting)
            });
        let backdrop = div()
            .id(BACKDROP_ID)
            .test_support()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .bg(base)
            .children(fields);
        if !drifting {
            return backdrop.into_any_element();
        }
        backdrop
            .with_animation(
                ElementId::Name(format!("{FADE_ID}-{cover}").into()),
                Animation::new(FADE_IN).with_easing(ease_out_quint()),
                Styled::opacity,
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;

    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, Bounds, Entity, Pixels, TestAppContext};
    use loom_domain::{PlaybackEvent, TrackId};

    use super::*;
    use crate::app_shell::library::PAGE_LAYER_ID;
    use crate::app_shell::player_bar::tests::{FIRST_TRACK, deliver, start_first_track_from};
    use crate::app_shell::player_bar::{EXPAND_ID, SHEET_SLIDE};
    use crate::app_shell::sidebar::SIDEBAR_ID;
    use crate::app_shell::test_support::{FakeConnector, FakeLibrary, OpenedAlbum, click};

    const SECOND_TRACK: &str = "album-0-track-1";
    const SETTLE_FRAMES: usize = 4;
    const FIRST_FIELD: usize = 0;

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
        let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_track_covers()));
        let (opened, bar) = start_first_track_from(cx, connector)?;
        click(cx, opened.window, EXPAND_ID)?;
        settle(cx, opened.window);
        cx.executor().advance_clock(SHEET_SLIDE);
        settle(cx, opened.window);
        Some((opened, bar))
    }

    fn backdrop_cover(bar: &Entity<PlayerBar>, cx: &mut TestAppContext) -> Option<CoverArtId> {
        bar.update(cx, |bar, cx| bar.backdrop(cx))
            .map(|(cover, _)| cover)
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
        id: &'static str,
    ) -> Option<Bounds<Pixels>> {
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
        let Some((opened, _bar)) = sheet else { return };
        assert!(shows(cx, opened.window, (DRIFT_ID, FIRST_FIELD)));

        cx.update(|cx| cx.set_reduce_motion(true));

        assert!(shows(cx, opened.window, BACKDROP_ID));
        assert!(!shows(cx, opened.window, (DRIFT_ID, FIRST_FIELD)));
    }
}
