use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AppContext, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, TestSupportExt, div, point, px,
};
use loom_domain::{Lyrics, SyncedLyrics, Track, TrackId};

use super::PlayerBar;
use super::side_panel::PanelTab;
use crate::music_library::MusicLibrary;
use crate::theme::palette;

pub(in crate::app_shell) const LINES_ID: &str = "lyrics-lines";
const LINE_ID_PREFIX: &str = "lyrics-line";
pub(in crate::app_shell) const PLAIN_LYRICS_ID: &str = "lyrics-plain";
pub(in crate::app_shell) const LYRICS_STATUS_ID: &str = "lyrics-status";
const LOADING_LABEL: &str = "Loading lyrics…";
const MISSING_LABEL: &str = "No lyrics for this track";
const INSTRUMENTAL_MARK: &str = "♪";

const CONTENT_TOP: f32 = 24.0;
const LINE_SIZE: f32 = 20.0;
const LINE_PADDING_X: f32 = 8.0;
const LINE_PADDING_Y: f32 = 6.0;
const LINE_RADIUS: f32 = 8.0;
const PLAIN_SIZE: f32 = 16.0;
const STATUS_SIZE: f32 = 13.0;
const HALF: f32 = 2.0;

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

impl PlayerBar {
    pub(super) fn load_lyrics(&mut self, cx: &mut Context<Self>) {
        if self.panel != PanelTab::Lyrics {
            return;
        }
        let Some(track) = self.current().cloned() else {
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
        self.lyrics_line = None;
        let library = Arc::clone(&self.library);
        self.lyrics_fetch = Some(cx.spawn(async move |bar, cx| {
            let id = track.id.clone();
            let state = cx
                .background_spawn(async move { fetch(library.as_ref(), &track) })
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
        self.lyrics_line = None;
        self.follow_lyrics();
        cx.notify();
    }

    pub(super) fn follow_lyrics(&mut self) {
        let line = self
            .synced_lyrics()
            .and_then(|lyrics| lyrics.line_at(self.position));
        if line == self.lyrics_line {
            return;
        }
        self.lyrics_line = line;
        if let Some(index) = line {
            center_line(&self.lyrics_scroll, index);
        }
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
        let lines = synced.lines().iter().enumerate().map(|(index, line)| {
            let current = self.lyrics_line == Some(index);
            let start = line.start;
            let text = if line.text.is_empty() {
                SharedString::from(INSTRUMENTAL_MARK)
            } else {
                SharedString::from(line.text.clone())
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
                .map(|row| {
                    if current {
                        row.text_color(palette(cx).text)
                    } else {
                        row.text_color(palette(cx).muted_text)
                    }
                })
                .on_click(cx.listener(move |bar, _, window, cx| bar.seek_to(start, window, cx)))
                .child(text)
        });
        div()
            .id(LINES_ID)
            .test_support()
            .flex_1()
            .min_h_0()
            .mt(px(CONTENT_TOP))
            .overflow_y_scroll()
            .track_scroll(&self.lyrics_scroll)
            .children(lines)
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

fn center_line(scroll: &ScrollHandle, index: usize) {
    let Some(line) = scroll.bounds_for_item(index) else {
        scroll.scroll_to_item(index);
        return;
    };
    let viewport = scroll.bounds();
    let offset = scroll.offset();
    let top_in_content = line.top() - viewport.top() - offset.y;
    let centered = (viewport.size.height - line.size.height) / HALF - top_in_content;
    let lowest = -scroll.max_offset().y;
    scroll.set_offset(point(offset.x, centered.clamp(lowest, px(0.0))));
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
        cx.read(|cx| bar.read(cx).lyrics_line)
    }

    fn requests(opened: &OpenedAlbum) -> Vec<TrackId> {
        opened.connector.library.lyrics_requests()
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
}
