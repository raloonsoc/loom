use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt, AppContext, Context, Div, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Pixels, Rgba, ScrollHandle, SharedString, StatefulInteractiveElement, Styled,
    Task, TestSupportExt, div, ease_out_quint, point, px,
};
use loom_domain::{Lyrics, SyncedLyrics, Track, TrackId};

use super::PlayerBar;
use crate::lyrics_index::LyricsIndex;
use crate::music_library::MusicLibrary;
use crate::theme::palette;

pub(in crate::app_shell) const LINES_ID: &str = "lyrics-lines";
const LINE_ID_PREFIX: &str = "lyrics-line";
const LINE_FADE_ID: &str = "lyrics-line-fade";
pub(in crate::app_shell) const PLAIN_LYRICS_ID: &str = "lyrics-plain";
pub(in crate::app_shell) const LYRICS_STATUS_ID: &str = "lyrics-status";
const LOADING_LABEL: &str = "Loading lyrics…";
const MISSING_LABEL: &str = "No lyrics for this track";
const INSTRUMENTAL_MARK: &str = "♪";

const CONTENT_TOP: f32 = 24.0;
const LINE_SIZE: f32 = 26.0;
const LINE_PADDING_X: f32 = 8.0;
const LINE_PADDING_Y: f32 = 10.0;
const LINE_RADIUS: f32 = 10.0;
const PLAIN_SIZE: f32 = 16.0;
const STATUS_SIZE: f32 = 13.0;

const FOCUS_FRACTION: f32 = 1.0 / 3.0;
const CURRENT_OPACITY: f32 = 1.0;
const NEAR_OPACITY: f32 = 0.45;
const FAR_OPACITY: f32 = 0.3;
const DISTANT_OPACITY: f32 = 0.2;
const LINE_FADE: Duration = Duration::from_millis(250);
const SCROLL_FRAME: Duration = Duration::from_millis(16);
const SCROLL_EASING: f32 = 0.2;
const SCROLL_SNAP: f32 = 0.5;
const SCROLL_MAX_FRAMES: usize = 120;

pub(in crate::app_shell) fn lyrics_line(index: usize) -> (&'static str, usize) {
    (LINE_ID_PREFIX, index)
}

pub(super) struct TrackLyrics {
    track: TrackId,
    state: LyricsState,
}

enum LyricsState {
    Loading,
    Found(Lyrics),
    Missing,
}

#[derive(Default)]
pub(super) struct LyricsView {
    pub(super) line: Option<usize>,
    previous_line: Option<usize>,
    generation: usize,
    pub(super) scroll: ScrollHandle,
    scroll_animation: Option<Task<()>>,
}

impl LyricsView {
    fn reset(&mut self) {
        self.line = None;
        self.previous_line = None;
        self.scroll_animation = None;
        self.scroll.set_offset(point(px(0.0), px(0.0)));
    }

    fn move_to(&mut self, line: Option<usize>) {
        self.previous_line = self.line;
        self.line = line;
        self.generation += 1;
    }
}

impl PlayerBar {
    pub(super) fn load_lyrics(&mut self, cx: &mut Context<Self>) {
        let Some(track) = self.current().filter(|track| !track.is_live()).cloned() else {
            return;
        };
        if self
            .lyrics
            .as_ref()
            .is_some_and(|lyrics| lyrics.track == track.id)
        {
            return;
        }
        self.lyrics = Some(TrackLyrics {
            track: track.id.clone(),
            state: LyricsState::Loading,
        });
        self.lyrics_view.reset();
        let library = Arc::clone(&self.library);
        let index = Arc::clone(&self.lyrics_index);
        self.lyrics_fetch = Some(cx.spawn(async move |bar, cx| {
            let id = track.id.clone();
            let state = cx
                .background_spawn(async move {
                    let state = fetch(library.as_ref(), &track);
                    if let LyricsState::Found(lyrics) = &state {
                        keep(index.as_ref(), &track, lyrics);
                    }
                    state
                })
                .await;
            let shown = bar.update(cx, |bar, cx| bar.show_lyrics(id, state, cx));
            if shown.is_err() {
                tracing::debug!("the player bar closed before the lyrics arrived");
            }
        }));
    }

    fn show_lyrics(&mut self, track: TrackId, state: LyricsState, cx: &mut Context<Self>) {
        if self.now.as_ref() != Some(&track) {
            return;
        }
        self.lyrics = Some(TrackLyrics { track, state });
        self.lyrics_view.reset();
        self.follow_lyrics(cx);
        cx.notify();
    }

    pub(super) fn follow_lyrics(&mut self, cx: &mut Context<Self>) {
        let line = self
            .synced_lyrics()
            .and_then(|lyrics| lyrics.line_at(self.position));
        if line == self.lyrics_view.line {
            return;
        }
        self.lyrics_view.move_to(line);
        if let Some(index) = line {
            self.scroll_to_line(index, cx);
        }
    }

    fn scroll_to_line(&mut self, index: usize, cx: &mut Context<Self>) {
        let easing = if cx.reduce_motion() {
            1.0
        } else {
            SCROLL_EASING
        };
        self.lyrics_view.scroll_animation = Some(cx.spawn(async move |bar, cx| {
            for _ in 0..SCROLL_MAX_FRAMES {
                cx.background_executor().timer(SCROLL_FRAME).await;
                let arrived = bar.update(cx, |bar, cx| bar.step_scroll(index, easing, cx));
                if !matches!(arrived, Ok(false)) {
                    return;
                }
            }
        }));
    }

    fn step_scroll(&self, index: usize, easing: f32, cx: &mut Context<Self>) -> bool {
        let scroll = &self.lyrics_view.scroll;
        let Some(target) = focus_offset(scroll, index) else {
            return false;
        };
        let offset = scroll.offset();
        let remaining = target - offset.y;
        let arrived = f32::from(remaining).abs() <= SCROLL_SNAP;
        let next = if arrived {
            target
        } else {
            offset.y + remaining * easing
        };
        scroll.set_offset(point(offset.x, next));
        cx.notify();
        arrived
    }

    fn synced_lyrics(&self) -> Option<&SyncedLyrics> {
        let lyrics = self.lyrics.as_ref()?;
        if self.now.as_ref() != Some(&lyrics.track) {
            return None;
        }
        match &lyrics.state {
            LyricsState::Found(Lyrics::Synced(synced)) => Some(synced),
            LyricsState::Found(Lyrics::Plain(_)) | LyricsState::Loading | LyricsState::Missing => {
                None
            }
        }
    }

    pub(super) fn render_lyrics(&self, panel: Div, cx: &mut Context<Self>) -> Div {
        let state = self
            .lyrics
            .as_ref()
            .filter(|lyrics| self.now.as_ref() == Some(&lyrics.track))
            .map(|lyrics| &lyrics.state);
        match state {
            Some(LyricsState::Found(Lyrics::Synced(synced))) => {
                panel.child(self.render_synced(synced, cx))
            }
            Some(LyricsState::Found(Lyrics::Plain(text))) => {
                panel.child(Self::render_plain(text, cx))
            }
            Some(LyricsState::Loading) => panel.child(Self::render_status(LOADING_LABEL, cx)),
            Some(LyricsState::Missing) | None => {
                panel.child(Self::render_status(MISSING_LABEL, cx))
            }
        }
    }

    fn render_synced(&self, synced: &SyncedLyrics, cx: &mut Context<Self>) -> impl IntoElement {
        let view = &self.lyrics_view;
        let animate = !cx.reduce_motion();
        let text_color = palette(cx).text;
        let lines = synced.lines().iter().enumerate().map(|(index, line)| {
            let start = line.start;
            let from = line_opacity(index, view.previous_line);
            let to = line_opacity(index, view.line);
            let text = if line.text.is_empty() {
                SharedString::from(INSTRUMENTAL_MARK)
            } else {
                SharedString::from(line.text.clone())
            };
            let label = div().child(text);
            let label = if animate && (from - to).abs() > f32::EPSILON {
                label
                    .with_animation(
                        (LINE_FADE_ID, view.generation),
                        Animation::new(LINE_FADE).with_easing(ease_out_quint()),
                        move |label, progress| {
                            label.text_color(faded(text_color, from + (to - from) * progress))
                        },
                    )
                    .into_any_element()
            } else {
                label.text_color(faded(text_color, to)).into_any_element()
            };
            div()
                .id(lyrics_line(index))
                .test_support()
                .px(px(LINE_PADDING_X))
                .py(px(LINE_PADDING_Y))
                .rounded(px(LINE_RADIUS))
                .cursor_pointer()
                .text_size(px(LINE_SIZE))
                .font_weight(FontWeight::BOLD)
                .hover(|style| style.bg(palette(cx).hover_background))
                .on_click(cx.listener(move |bar, _, window, cx| bar.seek_to(start, window, cx)))
                .child(label)
        });
        let tail = view.scroll.bounds().size.height * (1.0 - FOCUS_FRACTION);
        div()
            .id(LINES_ID)
            .test_support()
            .flex_1()
            .min_h_0()
            .mt(px(CONTENT_TOP))
            .overflow_y_scroll()
            .track_scroll(&view.scroll)
            .children(lines)
            .child(div().h(tail).flex_none())
    }

    fn render_plain(text: &str, cx: &Context<Self>) -> impl IntoElement {
        div()
            .id(PLAIN_LYRICS_ID)
            .test_support()
            .flex_1()
            .min_h_0()
            .mt(px(CONTENT_TOP))
            .px(px(LINE_PADDING_X))
            .overflow_y_scroll()
            .text_size(px(PLAIN_SIZE))
            .text_color(palette(cx).text)
            .whitespace_normal()
            .children(
                text.lines()
                    .map(|line| div().child(SharedString::from(line.to_owned()))),
            )
    }

    fn render_status(label: &'static str, cx: &Context<Self>) -> impl IntoElement {
        div()
            .id(LYRICS_STATUS_ID)
            .test_support()
            .mt(px(CONTENT_TOP))
            .px(px(LINE_PADDING_X))
            .text_size(px(STATUS_SIZE))
            .text_color(palette(cx).muted_text)
            .child(label)
    }
}

fn fetch(library: &dyn MusicLibrary, track: &Track) -> LyricsState {
    match library.lyrics(track) {
        Ok(Some(lyrics)) => LyricsState::Found(lyrics),
        Ok(None) => LyricsState::Missing,
        Err(error) => {
            tracing::debug!(%error, track_id = %track.id, "lyrics unavailable");
            LyricsState::Missing
        }
    }
}

fn keep(index: &dyn LyricsIndex, track: &Track, lyrics: &Lyrics) {
    if let Err(error) = index.keep(track, lyrics) {
        tracing::warn!(%error, track_id = %track.id, "could not keep the lyrics for search");
    }
}

fn line_opacity(index: usize, current: Option<usize>) -> f32 {
    let Some(current) = current else {
        return NEAR_OPACITY;
    };
    match index.abs_diff(current) {
        0 => CURRENT_OPACITY,
        1 => NEAR_OPACITY,
        2 => FAR_OPACITY,
        _ => DISTANT_OPACITY,
    }
}

fn faded(color: Rgba, opacity: f32) -> Rgba {
    Rgba {
        a: color.a * opacity,
        ..color
    }
}

fn focus_offset(scroll: &ScrollHandle, index: usize) -> Option<Pixels> {
    let line = scroll.bounds_for_item(index)?;
    let viewport = scroll.bounds();
    let top_in_content = line.top() - viewport.top();
    let focused = viewport.size.height * FOCUS_FRACTION - top_in_content;
    let lowest = -scroll.max_offset().y;
    Some(focused.clamp(lowest, px(0.0)))
}

#[cfg(test)]
mod tests {
    use gpui_kit as gpui;

    use std::time::Duration;

    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext};
    use loom_audio::Command;
    use loom_domain::{LyricLine, Lyrics, LyricsOffset, PlaybackEvent, SyncedLyrics, TrackId};

    use super::*;
    use crate::app_shell::player_bar::side_panel::{LYRICS_TAB_ID, UP_NEXT_TAB_ID};
    use crate::app_shell::player_bar::tests::{deliver, last_command, start_first_track_from};
    use crate::app_shell::player_bar::{EXPAND_ID, sheet::SHEET_SLIDE};
    use crate::app_shell::test_support::{FakeConnector, FakeLibrary, OpenedAlbum, click};

    const FIRST_TRACK: &str = "album-0-track-0";
    const SECOND_TRACK: &str = "album-0-track-1";
    const LINE_STARTS: [u64; 3] = [0, 12_500, 30_000];
    const PLAIN_TEXT: &str = "First verse\nSecond verse";
    const LONG_LYRICS_LINES: u64 = 40;
    const LONG_LINE_SPACING_MS: u64 = 4_000;
    const MIDDLE_LINE: u64 = 10;
    const LATE_LINE: u64 = 25;
    const SETTLE_TIME: Duration = Duration::from_secs(2);
    const FOCUS_TOLERANCE: f32 = 1.0;

    fn synced() -> Lyrics {
        let lines = LINE_STARTS
            .iter()
            .enumerate()
            .map(|(index, &millis)| LyricLine {
                start: Duration::from_millis(millis),
                text: format!("Line {index}"),
            })
            .collect();
        Lyrics::Synced(SyncedLyrics::new(lines, LyricsOffset::default()))
    }

    fn long_synced() -> Lyrics {
        let lines = (0..LONG_LYRICS_LINES)
            .map(|index| LyricLine {
                start: Duration::from_millis(index * LONG_LINE_SPACING_MS),
                text: format!("Line {index}"),
            })
            .collect();
        Lyrics::Synced(SyncedLyrics::new(lines, LyricsOffset::default()))
    }

    fn settle(opened: &OpenedAlbum, cx: &mut TestAppContext) {
        for _ in 0..2 {
            let rendered = cx.update_window(opened.window, |_, window, cx| window.render_frame(cx));
            assert!(rendered.is_ok(), "the window renders");
            cx.executor().advance_clock(SETTLE_TIME);
            cx.run_until_parked();
        }
    }

    fn sing_line(opened: &OpenedAlbum, cx: &mut TestAppContext, line: u64) {
        progress(opened, cx, line * LONG_LINE_SPACING_MS);
        settle(opened, cx);
    }

    fn scroll_offset(bar: &Entity<PlayerBar>, cx: &TestAppContext) -> f32 {
        cx.read(|cx| f32::from(bar.read(cx).lyrics_view.scroll.offset().y))
    }

    fn distance_from_focus(bar: &Entity<PlayerBar>, cx: &TestAppContext, line: u64) -> Option<f32> {
        cx.read(|cx| {
            let scroll = &bar.read(cx).lyrics_view.scroll;
            let item = scroll.bounds_for_item(usize::try_from(line).ok()?)?;
            let viewport = scroll.bounds();
            let visible_top = item.top() + scroll.offset().y;
            let focus = viewport.top() + viewport.size.height / 3.0;
            Some(f32::from(visible_top - focus).abs())
        })
    }

    fn lyrics_open(
        cx: &mut TestAppContext,
        library: FakeLibrary,
    ) -> Option<(OpenedAlbum, Entity<PlayerBar>)> {
        let connector = Arc::new(FakeConnector::with_library(library));
        let (opened, bar) = start_first_track_from(cx, connector)?;
        click(cx, opened.window, EXPAND_ID)?;
        cx.update_window(opened.window, |_, window, cx| window.render_frame(cx))
            .ok()?;
        cx.executor().advance_clock(SHEET_SLIDE);
        cx.run_until_parked();
        click(cx, opened.window, LYRICS_TAB_ID)?;
        cx.run_until_parked();
        Some((opened, bar))
    }

    fn shows(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) -> bool {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(id).is_some()
        })
        .unwrap_or(false)
    }

    fn progress(opened: &OpenedAlbum, cx: &mut TestAppContext, millis: u64) {
        deliver(
            opened,
            cx,
            vec![PlaybackEvent::Progress {
                position: Duration::from_millis(millis),
            }],
        );
    }

    fn highlighted(bar: &Entity<PlayerBar>, cx: &TestAppContext) -> Option<usize> {
        cx.read(|cx| bar.read(cx).lyrics_view.line)
    }

    fn requests(opened: &OpenedAlbum) -> Vec<TrackId> {
        opened.connector.library.lyrics_requests()
    }

    #[gpui::test]
    fn a_started_track_keeps_its_lyrics_for_search_with_the_tab_closed(cx: &mut TestAppContext) {
        let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_lyrics(
            synced(),
        )));
        let started = start_first_track_from(cx, Arc::clone(&connector));
        assert!(started.is_some(), "a track plays");
        let Some((opened, _bar)) = started else {
            return;
        };

        let fetched = requests(&opened);

        assert_eq!(fetched.len(), 1, "the started track's lyrics are fetched");
        assert_eq!(connector.lyrics.kept(), fetched);
    }

    #[gpui::test]
    fn opening_the_lyrics_tab_fetches_the_playing_tracks_lyrics_once(cx: &mut TestAppContext) {
        let opened = lyrics_open(cx, FakeLibrary::with_lyrics(synced()));
        assert!(opened.is_some(), "the lyrics tab opens");
        let Some((opened, _bar)) = opened else { return };

        assert!(click(cx, opened.window, UP_NEXT_TAB_ID).is_some());
        assert!(click(cx, opened.window, LYRICS_TAB_ID).is_some());
        cx.run_until_parked();

        assert_eq!(
            requests(&opened),
            TrackId::try_from(FIRST_TRACK)
                .into_iter()
                .collect::<Vec<_>>()
        );
        assert!(shows(cx, opened.window, LINES_ID));
    }

    #[gpui::test]
    fn the_highlight_follows_progress_and_seeks_backwards(cx: &mut TestAppContext) {
        let opened = lyrics_open(cx, FakeLibrary::with_lyrics(synced()));
        assert!(opened.is_some(), "the lyrics tab opens");
        let Some((opened, bar)) = opened else { return };

        assert_eq!(highlighted(&bar, cx), Some(0));
        progress(&opened, cx, 13_000);
        assert_eq!(highlighted(&bar, cx), Some(1));
        progress(&opened, cx, 31_000);
        assert_eq!(highlighted(&bar, cx), Some(2));
        progress(&opened, cx, 5_000);

        assert_eq!(highlighted(&bar, cx), Some(0));
    }

    #[gpui::test]
    fn clicking_a_line_seeks_to_where_it_is_sung(cx: &mut TestAppContext) {
        let opened = lyrics_open(cx, FakeLibrary::with_lyrics(synced()));
        assert!(opened.is_some(), "the lyrics tab opens");
        let Some((opened, bar)) = opened else { return };

        assert!(click(cx, opened.window, lyrics_line(2)).is_some());

        let target = Duration::from_millis(LINE_STARTS[2]);
        assert_eq!(last_command(&opened), Some(Command::Seek(target)));
        assert_eq!(cx.read(|cx| bar.read(cx).position), target);
        assert_eq!(highlighted(&bar, cx), Some(2));
    }

    #[gpui::test]
    fn plain_lyrics_show_as_static_text(cx: &mut TestAppContext) {
        let library = FakeLibrary::with_lyrics(Lyrics::Plain(PLAIN_TEXT.to_owned()));
        let opened = lyrics_open(cx, library);
        assert!(opened.is_some(), "the lyrics tab opens");
        let Some((opened, bar)) = opened else { return };

        progress(&opened, cx, 13_000);

        assert!(shows(cx, opened.window, PLAIN_LYRICS_ID));
        assert_eq!(highlighted(&bar, cx), None);
    }

    #[gpui::test]
    fn a_track_without_lyrics_shows_the_empty_state(cx: &mut TestAppContext) {
        let opened = lyrics_open(cx, FakeLibrary::default());
        assert!(opened.is_some(), "the lyrics tab opens");
        let Some((opened, _bar)) = opened else { return };

        assert!(shows(cx, opened.window, LYRICS_STATUS_ID));
        assert!(!shows(cx, opened.window, PLAIN_LYRICS_ID));
    }

    #[gpui::test]
    fn the_next_track_brings_its_own_lyrics(cx: &mut TestAppContext) {
        let opened = lyrics_open(cx, FakeLibrary::with_lyrics(synced()));
        assert!(opened.is_some(), "the lyrics tab opens");
        let Some((opened, _bar)) = opened else { return };

        let started = TrackId::try_from(SECOND_TRACK).map(PlaybackEvent::TrackStarted);
        deliver(&opened, cx, started.into_iter().collect());

        let expected = [FIRST_TRACK, SECOND_TRACK]
            .map(TrackId::try_from)
            .into_iter()
            .collect::<Result<Vec<_>, _>>();
        assert_eq!(requests(&opened), expected.unwrap_or_default());
    }

    #[gpui::test]
    fn the_current_line_settles_a_third_of_the_way_down_after_scrolling(cx: &mut TestAppContext) {
        let opened = lyrics_open(cx, FakeLibrary::with_lyrics(long_synced()));
        assert!(opened.is_some(), "the lyrics tab opens");
        let Some((opened, bar)) = opened else { return };
        settle(&opened, cx);

        sing_line(&opened, cx, MIDDLE_LINE);
        sing_line(&opened, cx, LATE_LINE);

        let distance = distance_from_focus(&bar, cx, LATE_LINE);
        assert!(
            distance.is_some_and(|distance| distance <= FOCUS_TOLERANCE),
            "the line sits {distance:?} px away from the focus point"
        );
    }

    #[gpui::test]
    fn the_next_track_starts_its_lyrics_from_the_top(cx: &mut TestAppContext) {
        let opened = lyrics_open(cx, FakeLibrary::with_lyrics(long_synced()));
        assert!(opened.is_some(), "the lyrics tab opens");
        let Some((opened, bar)) = opened else { return };
        settle(&opened, cx);
        sing_line(&opened, cx, LATE_LINE);
        assert!(scroll_offset(&bar, cx) < 0.0, "the lyrics scrolled down");

        let started = TrackId::try_from(SECOND_TRACK).map(PlaybackEvent::TrackStarted);
        deliver(&opened, cx, started.into_iter().collect());
        settle(&opened, cx);

        assert!(scroll_offset(&bar, cx).abs() < f32::EPSILON);
    }
}
