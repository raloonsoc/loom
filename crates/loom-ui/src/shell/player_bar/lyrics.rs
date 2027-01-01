use std::sync::Arc;
use std::time::Duration;

use loom_domain::{Lyrics, SungText, SyncedLyrics, Track, TrackId};
use rune::{
    Anim, Cursor, Curve, Cx, El, RetainedRegion, ScrollGlide, ScrollSpec, Spring, TextStyle,
    Transition, Tx, col, el, text,
};

use super::Player;
use super::sheet::SheetScale;
use super::side_panel::PanelTab;
use crate::background::Change;
use crate::shell::Shell;
use crate::shell::library::PageId;
use crate::theme::ActiveTheme;
use crate::visual::easing::EASE_OUT_QUINT;
use crate::visual::fade_lyrics_edges;
use crate::visual::hoverable;
use crate::{MusicLibrary, Palette};

use ink::{LineStyle, LyricsInk};

mod ink;
mod sweep;

pub(in crate::shell) const LINES_KEY: &str = "lyrics-lines";
const WORDS_KEY: &str = "lyrics-words";
const LINE_ID_PREFIX: &str = "lyrics-line";
const SCROLL_ID: &str = "lyrics-scroll";
pub(in crate::shell) const PLAIN_KEY: &str = "lyrics-plain";
pub(in crate::shell) const STATUS_KEY: &str = "lyrics-status";
const LOADING_LABEL: &str = "Loading lyrics…";
const MISSING_LABEL: &str = "No lyrics for this track";
const LYRICS_TASK: &str = "loom-track-lyrics";

const CONTENT_TOP: f32 = 18.0;
const LINE_SIZE: f32 = 29.0;
const LINE_HEIGHT: f32 = 1.21;
const LINE_TRACKING: f32 = -0.025;
const BOLD: f32 = 700.0;
const NORMAL: f32 = 400.0;
const LINE_PADDING_X: f32 = 12.0;
const LINE_PADDING_Y: f32 = 9.0;
const LINE_RADIUS: f32 = 14.0;
const PLAIN_SIZE: f32 = 18.0;
const PLAIN_LINE_HEIGHT: f32 = 1.6;
const STATUS_SIZE: f32 = 15.0;

const FOCUS_FRACTION: f32 = 0.5;
const LINE_FADE: Duration = Duration::from_millis(250);
const SCROLL_SPRING: Spring = Spring::new(0.25, 0.0);

pub(in crate::shell) fn lyrics_line(index: usize) -> String {
    format!("{LINE_ID_PREFIX}-{index}")
}

pub(in crate::shell) struct TrackLyrics {
    pub(super) track: TrackId,
    pub(super) state: LyricsState,
}

pub(in crate::shell) enum LyricsState {
    Loading,
    Found(Lyrics),
    Missing,
}

#[derive(Default)]
pub(in crate::shell) struct LyricsView {
    pub(super) line: Option<usize>,
    generation: usize,
    clock: sweep::SungClock,
    pub(super) sung: Option<SungText>,
    region: RetainedRegion,
}

impl LyricsView {
    fn reset(&mut self, tx: &mut Tx) {
        self.line = None;
        self.sung = None;
        self.clock = sweep::SungClock::default();
        tx.scroll_to_instant(LINES_KEY, 0.0, 0.0);
    }

    fn move_to(&mut self, line: Option<usize>) {
        self.line = line;
        self.generation += 1;
        self.sung = None;
        self.region = RetainedRegion::new();
    }
}

impl Player {
    pub(super) fn lyrics_shown(&self) -> bool {
        self.sheet == super::Sheet::Open && self.panel == PanelTab::Lyrics
    }

    pub(super) fn shown_lyric_line(&self) -> Option<usize> {
        self.lyrics_view.line.filter(|_| self.lyrics_shown())
    }

    pub(super) fn follow_lyrics(&mut self) -> bool {
        let line = self
            .synced_lyrics()
            .and_then(|lyrics| lyrics.line_at(self.position));
        if line == self.lyrics_view.line {
            return false;
        }
        self.lyrics_view.move_to(line);
        true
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
}

impl Shell {
    pub(super) fn load_lyrics(&mut self, owner: PageId, tx: &mut Tx) {
        let Some(browser) = self.browser_owned(owner) else {
            return;
        };
        let Some(track) = browser
            .player
            .as_ref()
            .and_then(Player::current)
            .filter(|track| !track.is_live())
            .cloned()
        else {
            return;
        };
        if browser
            .player
            .as_ref()
            .and_then(|player| player.lyrics.as_ref())
            .is_some_and(|lyrics| lyrics.track == track.id)
        {
            return;
        }
        let library = Arc::clone(&browser.library);
        let index = Arc::clone(&browser.lyrics);
        let id = track.id.clone();
        if let Some(player) = self
            .browser_owned_mut(owner)
            .and_then(|browser| browser.player.as_mut())
        {
            player.lyrics = Some(TrackLyrics {
                track: track.id.clone(),
                state: LyricsState::Loading,
            });
            player.lyrics_view.reset(tx);
        }
        let fetched = track;
        let task = self.background.run(
            LYRICS_TASK,
            move || {
                let state = fetch(library.as_ref(), &fetched);
                if let LyricsState::Found(lyrics) = &state {
                    keep(index.as_ref(), &fetched, lyrics);
                }
                state
            },
            move |shell, state, tx| {
                let Some(player) = shell
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.player.as_mut())
                else {
                    return Change::Silent;
                };
                if player.now.as_ref() != Some(&id) {
                    return Change::Silent;
                }
                player.lyrics = Some(TrackLyrics {
                    track: id.clone(),
                    state,
                });
                player.lyrics_view.reset(tx);
                player.follow_lyrics();
                Change::Visible
            },
        );
        match task {
            Ok(task) => {
                if let Some(player) = self
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.player.as_mut())
                {
                    player.lyrics_fetch = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not schedule loading the lyrics"),
        }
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

fn keep(index: &dyn crate::LyricsIndex, track: &Track, lyrics: &Lyrics) {
    if let Err(error) = index.keep(track, lyrics) {
        tracing::warn!(%error, track_id = %track.id, "could not keep the lyrics for search");
    }
}

pub(super) fn render(
    player: &Player,
    panel: El,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: SheetScale,
) -> El {
    let state = player
        .lyrics
        .as_ref()
        .filter(|lyrics| player.now.as_ref() == Some(&lyrics.track))
        .map(|lyrics| &lyrics.state);
    match state {
        Some(LyricsState::Found(Lyrics::Synced(synced))) => {
            panel.child(render_synced(player, synced, cx, theme, scale))
        }
        Some(LyricsState::Found(Lyrics::Plain(text))) => {
            panel.child(render_plain(text, theme, scale))
        }
        Some(LyricsState::Loading) => panel.child(render_status(LOADING_LABEL, theme, scale)),
        Some(LyricsState::Missing) | None => {
            panel.child(render_status(MISSING_LABEL, theme, scale))
        }
    }
}

fn render_synced(
    player: &Player,
    synced: &SyncedLyrics,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: SheetScale,
) -> El {
    let palette = &theme.palette;
    let ink = LyricsInk::new(palette);
    let view = &player.lyrics_view;
    let animate = !cx.is_reduced_motion();
    let style = LineStyle {
        font: line_font(scale),
        ink,
    };
    let lines = synced.lines().iter().enumerate().map(|(index, line)| {
        let start = line.start;
        let is_current = view.line == Some(index);
        let word_timed = is_current && !line.words.is_empty();
        let text_opacity = ink.text_opacity(is_current);
        let dimming = ink.line_opacity(index, view.line) / text_opacity;
        let curve: Anim = if animate {
            Curve::tween(LINE_FADE.as_secs_f32(), EASE_OUT_QUINT).into()
        } else {
            Anim::INSTANT
        };
        let words = col()
            .key(WORDS_KEY)
            .w_full()
            .opacity(dimming)
            .opacity_motion(curve);
        let words = if word_timed {
            words.retained(&view.region, move |shell: &Shell, _| {
                shell.sung_line(index, &style)
            })
        } else {
            words.child(
                style
                    .text(line, is_current)
                    .opacity(text_opacity)
                    .opacity_motion(curve),
            )
        };
        hoverable(col(), palette)
            .key(lyrics_line(index))
            .w_full()
            .px(scale.px(LINE_PADDING_X))
            .py(scale.px(LINE_PADDING_Y))
            .radius(scale.px(LINE_RADIUS))
            .cursor(Cursor::Pointer)
            .motion(Spring::NONE)
            .on_press(move |shell: &mut Shell, _: &mut Tx| shell.seek_to(start))
            .children(
                ink.current_mark(scale.px(LINE_PADDING_Y))
                    .filter(|_| is_current),
            )
            .child(words)
    });
    let viewport = cx.layout(LINES_KEY).unwrap_or([0.0; 4]);
    let tail = viewport[3] * (1.0 - FOCUS_FRACTION);
    let mut viewport_el = soften_edges(
        col()
            .key(LINES_KEY)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .mt(scale.px(CONTENT_TOP))
            .scroll(ScrollSpec::default())
            .transition(Transition::none())
            .children(lines)
            .child(el().h(tail).shrink_by(0.0)),
        palette,
    );
    if let Some(target) = view.line.and_then(|line| focus_target(cx, viewport, line)) {
        let key = format!("{SCROLL_ID}-{}", view.generation);
        viewport_el = viewport_el.child(el().key(key).h(0.0).on_mount_any(move |tx| {
            tx.scroll_to_glide(
                LINES_KEY,
                0.0,
                target,
                ScrollGlide::new().pre_jump(false).spring(SCROLL_SPRING),
            );
        }));
    }
    viewport_el
}

fn focus_target(cx: &Cx<Shell>, viewport: [f32; 4], line: usize) -> Option<f32> {
    let item = cx.layout(&lyrics_line(line))?;
    let top_in_content = item[1] - viewport[1];
    let above = ((viewport[3] - item[3]) * FOCUS_FRACTION).max(0.0);
    Some((top_in_content - above).max(0.0))
}

fn line_font(scale: SheetScale) -> TextStyle {
    let font = scale.lyrics_text(LINE_SIZE, BOLD, LINE_HEIGHT);
    font.tracking(font.size * LINE_TRACKING)
}

fn render_plain(content: &str, theme: &ActiveTheme, scale: SheetScale) -> El {
    let palette: &Palette = &theme.palette;
    soften_edges(
        col()
            .key(PLAIN_KEY)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .mt(scale.px(CONTENT_TOP))
            .px(scale.px(LINE_PADDING_X))
            .scroll(ScrollSpec::default())
            .children(content.lines().map(|line| {
                text(line.to_owned())
                    .w_full()
                    .wrap()
                    .font(scale.lyrics_text(PLAIN_SIZE, NORMAL, PLAIN_LINE_HEIGHT))
                    .color(palette.text.into())
            })),
        palette,
    )
}

fn soften_edges(viewport: El, palette: &Palette) -> El {
    if palette.contrast.is_increased() {
        viewport
    } else {
        fade_lyrics_edges(viewport)
    }
}

fn render_status(label: &'static str, theme: &ActiveTheme, scale: SheetScale) -> El {
    el().key(STATUS_KEY)
        .mt(scale.px(CONTENT_TOP))
        .px(scale.px(LINE_PADDING_X))
        .child(
            text(label)
                .font(scale.text(STATUS_SIZE, NORMAL))
                .color(theme.palette.muted_text.into()),
        )
}

#[cfg(test)]
mod tests;
