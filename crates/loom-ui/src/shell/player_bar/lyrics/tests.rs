use std::sync::Arc;
use std::time::{Duration, SystemTime};

use loom_audio::Command;
use loom_domain::{
    LyricLine, Lyrics, LyricsOffset, MediaControlRequest, PlaybackEvent, PlaybackState, Settings,
    SungText, SyncedLyrics, TrackId, WordCue,
};
use rune::render::Kind;
use rune::{Env, Key, KeyPlatform, Mods, Runtime};

use super::super::SHEET_SLIDE;
use super::super::side_panel::{LYRICS_TAB_ID, SIDE_PANEL_KEY, UP_NEXT_TAB_ID};
use super::super::tests::{
    EVENT_POLL_INTERVAL, FIRST_TRACK, SECOND_TRACK, clocked_runtime, default_tracks, last_command,
    player, press, start_track, tick,
};
use super::super::view::{EXPAND_KEY, PROGRESS_KEY};
use super::ink::{NEAR_OPACITY, UNSUNG_OPACITY};
use super::*;
use crate::ServerConnector;
use crate::SettingsStore;
use crate::background::Executor;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{
    FakeConnector, FakeLibrary, MediaProbe, MemorySettings, fake_media, saved_server,
};
use crate::shell::media_bridge::MEDIA_POLL_INTERVAL;
use crate::shell::test_support::{
    click, edge_fades, pump, reset_view_renders, settle, view_renders,
};
use crate::shell::{INITIAL_SIZE, MediaSource, Startup, app_with_executor};
use crate::visual::LYRICS_EDGE_FADE;

mod increased_contrast;

const LINE_STARTS: [u64; 3] = [0, 12_500, 30_000];
const PLAIN_TEXT: &str = "First verse\nSecond verse";
const LONG_LYRICS_LINES: u64 = 40;
const LONG_LINE_SPACING_MS: u64 = 4_000;
const MIDDLE_LINE: u64 = 10;
const LATE_LINE: u64 = 25;
const SETTLE_TIME: Duration = Duration::from_secs(2);
const FOCUS_TOLERANCE: f32 = 1.0;
const WORDS_OF_A_LONG_LINE: usize = 30;
const WORDS_OF_AN_ENDLESS_LINE: usize = 400;
const MID_SCROLL: f32 = 200.0;
const WIDE_WINDOW: (f32, f32) = (1600.0, 900.0);
const NOTICEABLE_GROWTH: f32 = 1.2;

type LyricsRuntime = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

fn synced() -> Lyrics {
    let lines = LINE_STARTS
        .iter()
        .enumerate()
        .map(|(index, &millis)| {
            LyricLine::new(Duration::from_millis(millis), format!("Line {index}"))
        })
        .collect();
    Lyrics::Synced(SyncedLyrics::new(lines, LyricsOffset::default()))
}

fn long_synced() -> Lyrics {
    let lines = (0..LONG_LYRICS_LINES)
        .map(|index| {
            LyricLine::new(
                Duration::from_millis(index * LONG_LINE_SPACING_MS),
                format!("Line {index}"),
            )
        })
        .collect();
    Lyrics::Synced(SyncedLyrics::new(lines, LyricsOffset::default()))
}

fn runtime_with_lyrics(lyrics: Option<Lyrics>, settings: Settings) -> LyricsRuntime {
    let library = lyrics.map_or_else(FakeLibrary::default, FakeLibrary::with_lyrics);
    let (mut runtime, executor, connector) = clocked_runtime(library, settings);
    start_track(&mut runtime, &connector, default_tracks());
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    (runtime, executor, connector)
}

fn lyrics_open(lyrics: Option<Lyrics>) -> LyricsRuntime {
    lyrics_open_with(lyrics, Settings::default())
}

fn lyrics_open_with(lyrics: Option<Lyrics>, settings: Settings) -> LyricsRuntime {
    let (mut runtime, executor, connector) = runtime_with_lyrics(lyrics, settings);
    click(&mut runtime, EXPAND_KEY);
    super::super::tests::advance(&mut runtime, &executor, SHEET_SLIDE);
    click(&mut runtime, LYRICS_TAB_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor, connector)
}

fn media_lyrics_open(
    lyrics: Option<Lyrics>,
) -> (
    Runtime<Shell>,
    Arc<ManualExecutor>,
    Arc<FakeConnector>,
    MediaProbe,
) {
    let library = lyrics.map_or_else(FakeLibrary::default, FakeLibrary::with_lyrics);
    let connector = Arc::new(FakeConnector::with_library(library));
    let (media, probe) = fake_media();
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let startup = Startup {
        saved_server: Some(server),
        settings: Settings::default(),
        output_device: None,
        updater: None,
        media: Some(MediaSource::Prepared(media)),
    };
    let store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
    let executor = Arc::new(ManualExecutor::new());
    let app = app_with_executor(
        startup,
        Arc::clone(&connector) as Arc<dyn ServerConnector>,
        store,
        Arc::clone(&executor) as Arc<dyn Executor>,
    );
    let mut runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    runtime.set_key_platform(KeyPlatform::Mac);
    runtime.set_wall_time(SystemTime::UNIX_EPOCH);
    runtime.window_focus(true);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    start_track(&mut runtime, &connector, default_tracks());
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    click(&mut runtime, EXPAND_KEY);
    super::super::tests::advance(&mut runtime, &executor, SHEET_SLIDE);
    click(&mut runtime, LYRICS_TAB_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor, connector, probe)
}

fn media_seek(
    runtime: &mut Runtime<Shell>,
    executor: &ManualExecutor,
    probe: &MediaProbe,
    target: Duration,
) {
    probe.requests.deliver(MediaControlRequest::SeekTo(target));
    executor.advance(MEDIA_POLL_INTERVAL);
    pump(runtime, executor);
    runtime.frame(0.0);
}

fn deliver(
    runtime: &mut Runtime<Shell>,
    executor: &ManualExecutor,
    connector: &FakeConnector,
    events: Vec<PlaybackEvent>,
) {
    for event in events {
        connector.emit(event);
    }
    executor.advance(EVENT_POLL_INTERVAL);
    pump(runtime, executor);
    settle(runtime);
    runtime.frame(0.0);
}

fn progress(
    runtime: &mut Runtime<Shell>,
    executor: &ManualExecutor,
    connector: &FakeConnector,
    millis: u64,
) {
    deliver(
        runtime,
        executor,
        connector,
        vec![PlaybackEvent::Progress {
            position: Duration::from_millis(millis),
        }],
    );
}

fn highlighted(runtime: &Runtime<Shell>) -> Option<usize> {
    player(runtime).and_then(|player| player.lyrics_view.line)
}

fn requests(connector: &FakeConnector) -> Vec<TrackId> {
    connector.library.lyrics_requests()
}

fn line_text_opacity(runtime: &Runtime<Shell>, label: &str) -> Option<f32> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(label))
        .map(|element| element.opacity)
}

fn scroll_offset(runtime: &Runtime<Shell>) -> f64 {
    runtime.scroll_offset_f64(LINES_KEY).map_or(0.0, |(_, y)| y)
}

fn run_for(runtime: &mut Runtime<Shell>, duration: Duration) {
    const STEP: f64 = 1.0 / 30.0;
    let target = duration.as_secs_f64();
    let mut elapsed = 0.0;
    while elapsed < target {
        runtime.frame(STEP);
        elapsed += STEP;
    }
}

fn sing_line(
    runtime: &mut Runtime<Shell>,
    executor: &ManualExecutor,
    connector: &FakeConnector,
    line: u64,
) {
    progress(runtime, executor, connector, line * LONG_LINE_SPACING_MS);
    run_for(runtime, SETTLE_TIME);
    runtime.frame(0.0);
}

#[test]
fn a_started_track_keeps_its_lyrics_for_search_with_the_tab_closed() {
    let (runtime, _executor, connector) = runtime_with_lyrics(Some(synced()), Settings::default());

    let fetched = requests(&connector);

    assert_eq!(fetched.len(), 1, "the started track's lyrics are fetched");
    assert_eq!(connector.lyrics.kept(), fetched);
    assert!(runtime.presented(LINES_KEY).is_none());
}

#[test]
fn lyrics_comes_before_up_next_but_up_next_opens_first() {
    let (mut runtime, _executor, _connector) =
        runtime_with_lyrics(Some(synced()), Settings::default());
    click(&mut runtime, super::super::view::EXPAND_KEY);
    settle(&mut runtime);
    let left = |key| runtime.presented(key).map(|(rect, _)| rect[0]);

    assert!(left(LYRICS_TAB_ID).is_some());
    assert!(left(LYRICS_TAB_ID) < left(UP_NEXT_TAB_ID));
    assert!(runtime.presented(LINES_KEY).is_none());
}

#[test]
fn opening_the_lyrics_tab_fetches_the_playing_tracks_lyrics_once() {
    let (mut runtime, _executor, connector) = lyrics_open(Some(synced()));

    click(&mut runtime, UP_NEXT_TAB_ID);
    click(&mut runtime, LYRICS_TAB_ID);

    assert_eq!(
        requests(&connector),
        TrackId::try_from(FIRST_TRACK)
            .into_iter()
            .collect::<Vec<_>>()
    );
    assert!(runtime.presented(LINES_KEY).is_some());
}

#[test]
fn the_highlight_follows_progress_and_seeks_backwards() {
    let (mut runtime, executor, connector) = lyrics_open(Some(synced()));

    assert_eq!(highlighted(&runtime), Some(0));
    progress(&mut runtime, &executor, &connector, 13_000);
    assert_eq!(highlighted(&runtime), Some(1));
    progress(&mut runtime, &executor, &connector, 31_000);
    assert_eq!(highlighted(&runtime), Some(2));
    progress(&mut runtime, &executor, &connector, 5_000);

    assert_eq!(highlighted(&runtime), Some(0));
}

#[test]
fn clicking_a_line_seeks_to_where_it_is_sung() {
    let (mut runtime, _executor, connector) = lyrics_open(Some(synced()));

    click(&mut runtime, &lyrics_line(2));

    let target = Duration::from_millis(LINE_STARTS[2]);
    assert_eq!(last_command(&connector), Some(Command::Seek(target)));
    assert_eq!(player(&runtime).map(|player| player.position), Some(target));
    assert_eq!(highlighted(&runtime), Some(2));
}

#[test]
fn plain_lyrics_show_as_static_text() {
    let (mut runtime, executor, connector) =
        lyrics_open(Some(Lyrics::Plain(PLAIN_TEXT.to_owned())));

    progress(&mut runtime, &executor, &connector, 13_000);

    assert!(runtime.presented(PLAIN_KEY).is_some());
    assert_eq!(highlighted(&runtime), None);
}

#[test]
fn a_track_without_lyrics_shows_the_empty_state() {
    let (runtime, _executor, _connector) = lyrics_open(None);

    assert!(runtime.presented(STATUS_KEY).is_some());
    assert!(runtime.presented(PLAIN_KEY).is_none());
}

#[test]
fn the_next_track_brings_its_own_lyrics() {
    let (mut runtime, executor, connector) = lyrics_open(Some(synced()));

    let second = TrackId::try_from(SECOND_TRACK);
    assert!(second.is_ok());
    if let Ok(second) = second {
        deliver(
            &mut runtime,
            &executor,
            &connector,
            vec![PlaybackEvent::TrackStarted(second)],
        );
    }

    let expected = [FIRST_TRACK, SECOND_TRACK]
        .map(TrackId::try_from)
        .into_iter()
        .collect::<Result<Vec<_>, _>>();
    assert_eq!(requests(&connector), expected.unwrap_or_default());
}

#[test]
fn the_current_line_settles_in_the_middle_after_scrolling() {
    let (mut runtime, executor, connector) = lyrics_open(Some(long_synced()));
    settle(&mut runtime);
    run_for(&mut runtime, SETTLE_TIME);

    sing_line(&mut runtime, &executor, &connector, MIDDLE_LINE);
    sing_line(&mut runtime, &executor, &connector, LATE_LINE);

    let late = usize::try_from(LATE_LINE).unwrap_or_default();
    let line = runtime.presented(&lyrics_line(late));
    let viewport = runtime.presented(LINES_KEY);
    assert!(line.is_some() && viewport.is_some());
    if let (Some((line, _)), Some((viewport, _))) = (line, viewport) {
        let distance = (middle(line) - middle(viewport)).abs();
        assert!(
            distance <= FOCUS_TOLERANCE,
            "the line sits {distance} px away from the focus point"
        );
    }
}

fn middle(rect: [f32; 4]) -> f32 {
    rect[1] + rect[3] / 2.0
}

#[test]
fn a_very_long_line_is_centered_too_and_never_starts_above_the_panel() {
    for (words, centered) in [
        (WORDS_OF_A_LONG_LINE, true),
        (WORDS_OF_AN_ENDLESS_LINE, false),
    ] {
        let lines = (0..LONG_LYRICS_LINES)
            .map(|index| {
                LyricLine::new(
                    Duration::from_millis(index * LONG_LINE_SPACING_MS),
                    "word ".repeat(words),
                )
            })
            .collect();
        let lyrics = Lyrics::Synced(SyncedLyrics::new(lines, LyricsOffset::default()));
        let (mut runtime, executor, connector) = lyrics_open(Some(lyrics));
        settle(&mut runtime);
        run_for(&mut runtime, SETTLE_TIME);

        sing_line(&mut runtime, &executor, &connector, MIDDLE_LINE);

        let index = usize::try_from(MIDDLE_LINE).unwrap_or_default();
        let (Some((line, _)), Some((viewport, _))) = (
            runtime.presented(&lyrics_line(index)),
            runtime.presented(LINES_KEY),
        ) else {
            unreachable!("the lyrics are shown");
        };
        let away = if centered {
            assert!(line[3] < viewport[3]);
            middle(line) - middle(viewport)
        } else {
            assert!(line[3] > viewport[3]);
            line[1] - viewport[1]
        };
        assert!(away.abs() <= FOCUS_TOLERANCE, "{line:?} in {viewport:?}");
    }
}

#[test]
fn the_lyrics_reach_the_bottom_of_the_window() {
    let (mut runtime, _, _) = lyrics_open(Some(long_synced()));
    settle(&mut runtime);

    let (Some((lines, _)), Some((panel, _))) = (
        runtime.presented(LINES_KEY),
        runtime.presented(SIDE_PANEL_KEY),
    ) else {
        unreachable!("the lyrics are shown");
    };

    assert_eq!(lines[1] + lines[3], panel[1] + panel[3]);
}

#[test]
fn scrolled_lyrics_fade_more_strongly_than_other_lists() {
    let (mut runtime, _, _) = lyrics_open(Some(long_synced()));
    settle(&mut runtime);
    run_for(&mut runtime, SETTLE_TIME);
    runtime.update(|_, tx| tx.scroll_to_instant(LINES_KEY, 0.0, MID_SCROLL));
    runtime.frame(0.0);

    let fade = LYRICS_EDGE_FADE * Env::default().scale;
    assert_eq!(edge_fades(&runtime), [0.0, fade, 0.0, fade]);
}

#[test]
fn the_next_track_starts_its_lyrics_from_the_top() {
    let (mut runtime, executor, connector) = lyrics_open(Some(long_synced()));
    settle(&mut runtime);
    run_for(&mut runtime, SETTLE_TIME);
    sing_line(&mut runtime, &executor, &connector, LATE_LINE);
    assert!(scroll_offset(&runtime) > 0.0, "the lyrics scrolled down");

    let second = TrackId::try_from(SECOND_TRACK);
    assert!(second.is_ok());
    if let Ok(second) = second {
        deliver(
            &mut runtime,
            &executor,
            &connector,
            vec![PlaybackEvent::TrackStarted(second)],
        );
    }
    run_for(&mut runtime, SETTLE_TIME);

    assert!(scroll_offset(&runtime).abs() <= FLOAT_EPSILON);
}

#[test]
fn releasing_a_progress_drag_moves_the_highlight() {
    let (mut runtime, _executor, _connector) = lyrics_open(Some(synced()));
    let Some(([x, y, width, height], _)) = runtime.presented(PROGRESS_KEY) else {
        unreachable!("the open sheet has a progress slider");
    };
    let y = y + height / 2.0;
    let released = x + width * 0.7;
    runtime.pointer_down(x + width * 0.2, y);
    runtime.frame(0.0);
    runtime.pointer_move(released, y);
    runtime.frame(0.0);
    reset_view_renders();
    runtime.pointer_up(released, y);
    runtime.frame(0.0);

    assert_eq!(highlighted(&runtime), Some(2));
    assert!(view_renders() > 0, "the new highlight is drawn");
}

#[test]
fn a_keyboard_seek_moves_the_highlight() {
    let (mut runtime, _executor, connector) = lyrics_open(Some(synced()));
    press(&mut runtime, Key::Right, Mods::SHIFT);
    press(&mut runtime, Key::Right, Mods::SHIFT);
    reset_view_renders();
    press(&mut runtime, Key::Right, Mods::SHIFT);

    assert_eq!(highlighted(&runtime), Some(1));
    assert!(view_renders() > 0, "the new highlight is drawn");
    assert_eq!(
        last_command(&connector),
        Some(Command::Seek(Duration::from_secs(15)))
    );
}

#[test]
fn a_media_key_seek_moves_the_highlight() {
    let (mut runtime, executor, _connector, probe) = media_lyrics_open(Some(synced()));
    reset_view_renders();
    media_seek(&mut runtime, &executor, &probe, Duration::from_secs(31));

    assert_eq!(highlighted(&runtime), Some(2));
    assert!(view_renders() > 0, "the new highlight is drawn");
}

#[test]
fn restarting_the_same_track_moves_the_highlight_back_to_the_top() {
    let (mut runtime, executor, connector) = lyrics_open(Some(synced()));
    progress(&mut runtime, &executor, &connector, 31_000);
    assert_eq!(highlighted(&runtime), Some(2));
    let Ok(first) = TrackId::try_from(FIRST_TRACK) else {
        unreachable!("the fixture track id is valid");
    };
    reset_view_renders();
    connector.emit(PlaybackEvent::TrackStarted(first));
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    runtime.frame(0.0);

    assert_eq!(highlighted(&runtime), Some(0));
    assert!(view_renders() > 0, "the new highlight is drawn");
}

#[test]
fn hidden_lyrics_follow_progress_without_redrawing() {
    let (mut runtime, executor, connector) =
        runtime_with_lyrics(Some(synced()), Settings::default());
    reset_view_renders();
    connector.emit(PlaybackEvent::Progress {
        position: Duration::from_secs(31),
    });
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    runtime.frame(0.0);
    assert_eq!(highlighted(&runtime), Some(2));
    assert_eq!(view_renders(), 0, "closed lyrics do not rebuild the shell");

    click(&mut runtime, EXPAND_KEY);
    super::super::tests::advance(&mut runtime, &executor, SHEET_SLIDE);
    reset_view_renders();
    connector.emit(PlaybackEvent::Progress {
        position: Duration::from_secs(13),
    });
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    runtime.frame(0.0);
    assert_eq!(highlighted(&runtime), Some(1));
    assert_eq!(
        view_renders(),
        0,
        "up next does not rebuild on a lyric line"
    );

    click(&mut runtime, LYRICS_TAB_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    run_for(&mut runtime, SETTLE_TIME);
    let current = line_text_opacity(&runtime, "Line 1");
    let previous = line_text_opacity(&runtime, "Line 2");
    assert!(
        current.is_some_and(|opacity| opacity > 0.9),
        "the current line highlights {current:?}"
    );
    assert!(
        previous.is_some_and(|opacity| opacity < 0.5),
        "the old line dims {previous:?}"
    );
}

const FLOAT_EPSILON: f64 = 0.001;

const WORD_LINE_START: u64 = 10_000;
const NEXT_WORD_LINE_START: u64 = 14_000;
const SWEEP_FRAME: f64 = 0.05;
const SHARE_TOLERANCE: f32 = 0.02;
const FADE_TOLERANCE: f32 = 0.01;

fn word_timed() -> Lyrics {
    let at = Duration::from_millis;
    let line = |start: u64, text: &str| {
        LyricLine::new(at(start), text).with_cues(&[
            WordCue {
                start: at(start),
                end: Some(at(start + 1_000)),
                text: 0..4,
            },
            WordCue {
                start: at(start + 2_000),
                end: Some(at(start + 3_000)),
                text: 5..10,
            },
        ])
    };
    Lyrics::Synced(SyncedLyrics::new(
        vec![
            line(WORD_LINE_START, "Both sides"),
            line(NEXT_WORD_LINE_START, "Then never"),
        ],
        LyricsOffset::default(),
    ))
}

fn sung(runtime: &Runtime<Shell>) -> Option<SungText> {
    player(runtime).and_then(|player| player.lyrics_view.sung.clone())
}

fn share(runtime: &Runtime<Shell>) -> Option<f32> {
    match sung(runtime) {
        Some(SungText::During { share, .. }) => Some(share),
        Some(SungText::UpTo(_)) | None => None,
    }
}

fn is_near(share: Option<f32>, expected: f32) -> bool {
    share.is_some_and(|share| (share - expected).abs() < SHARE_TOLERANCE)
}

#[test]
fn words_fill_between_progress_reports_without_redrawing_the_shell() {
    let (mut runtime, executor, connector) = lyrics_open(Some(word_timed()));
    progress(&mut runtime, &executor, &connector, WORD_LINE_START);
    let before = share(&runtime);
    reset_view_renders();

    runtime.frame(SWEEP_FRAME);
    runtime.frame(SWEEP_FRAME);

    let after = share(&runtime);
    assert!(
        before
            .zip(after)
            .is_some_and(|(before, after)| after > before + 0.05),
        "the word fills from {before:?} to {after:?}"
    );
    assert_eq!(view_renders(), 0, "only the sung line is drawn again");
}

#[test]
fn pausing_freezes_the_word_being_sung() {
    let (mut runtime, executor, connector) = lyrics_open(Some(word_timed()));
    progress(&mut runtime, &executor, &connector, WORD_LINE_START + 500);
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StateChanged(PlaybackState::Paused)],
    );
    let paused = sung(&runtime);

    run_for(&mut runtime, SETTLE_TIME);

    assert!(paused.is_some());
    assert_eq!(sung(&runtime), paused);
}

#[test]
fn seeking_while_paused_moves_the_sung_words() {
    let (mut runtime, executor, connector) = lyrics_open(Some(word_timed()));
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StateChanged(PlaybackState::Paused)],
    );

    progress(
        &mut runtime,
        &executor,
        &connector,
        NEXT_WORD_LINE_START + 2_500,
    );
    assert_eq!(highlighted(&runtime), Some(1));
    assert!(is_near(share(&runtime), 0.5));

    progress(&mut runtime, &executor, &connector, WORD_LINE_START + 1_500);
    assert_eq!(highlighted(&runtime), Some(0));
    assert_eq!(sung(&runtime), Some(SungText::UpTo(4)));
}

#[test]
fn with_reduced_motion_a_word_lights_up_whole() {
    let (mut runtime, executor, connector) = lyrics_open(Some(word_timed()));
    runtime.set_system_reduced_motion(true);
    settle(&mut runtime);

    progress(&mut runtime, &executor, &connector, WORD_LINE_START + 100);

    assert_eq!(share(&runtime), Some(1.0));
}

#[test]
fn lyrics_without_word_times_have_no_sung_words() {
    let (mut runtime, executor, connector) = lyrics_open(Some(synced()));

    progress(&mut runtime, &executor, &connector, 13_000);

    assert_eq!(highlighted(&runtime), Some(1));
    assert_eq!(sung(&runtime), None);
}

#[test]
fn a_word_timed_line_stays_a_button_that_seeks() {
    let (mut runtime, executor, connector) = lyrics_open(Some(word_timed()));
    progress(&mut runtime, &executor, &connector, WORD_LINE_START + 1_500);
    run_for(&mut runtime, SETTLE_TIME);

    assert_eq!(line_text_opacity(&runtime, "Both sides"), Some(1.0));
    click(&mut runtime, &lyrics_line(0));

    assert_eq!(
        last_command(&connector),
        Some(Command::Seek(Duration::from_millis(WORD_LINE_START)))
    );
}

#[test]
fn frames_are_requested_only_while_words_fill() {
    let (mut runtime, executor, connector) = lyrics_open(Some(word_timed()));
    progress(&mut runtime, &executor, &connector, WORD_LINE_START + 3_500);
    run_for(&mut runtime, SETTLE_TIME);
    let after_the_last_word = runtime.next_wake();

    progress(&mut runtime, &executor, &connector, NEXT_WORD_LINE_START);
    progress(
        &mut runtime,
        &executor,
        &connector,
        NEXT_WORD_LINE_START + 100,
    );
    let while_filling = runtime.next_wake();

    assert_eq!(while_filling, Some(Duration::ZERO));
    assert_ne!(after_the_last_word, Some(Duration::ZERO));
}

#[test]
fn other_lines_are_dimmer_than_the_words_still_to_be_sung() {
    let (mut runtime, executor, connector) = lyrics_open(Some(word_timed()));
    progress(&mut runtime, &executor, &connector, WORD_LINE_START + 1_500);
    run_for(&mut runtime, SETTLE_TIME);

    let next = line_text_opacity(&runtime, "Then never");

    assert!(
        next.is_some_and(|opacity| opacity <= UNSUNG_OPACITY * 0.7),
        "the next line shows at {next:?}"
    );
}

fn fading_layers(runtime: &Runtime<Shell>) -> Vec<f32> {
    let settled = NEAR_OPACITY / UNSUNG_OPACITY;
    runtime
        .instances
        .iter()
        .filter(|instance| instance.kind().is_some_and(|kind| kind == Kind::Layer))
        .map(|layer| layer.fill[3])
        .filter(|&alpha| alpha > settled + FADE_TOLERANCE && alpha < 1.0 - FADE_TOLERANCE)
        .collect()
}

#[test]
fn lines_fade_when_the_song_moves_on() {
    let (mut runtime, executor, connector) = lyrics_open(Some(word_timed()));
    progress(&mut runtime, &executor, &connector, WORD_LINE_START + 1_500);
    run_for(&mut runtime, SETTLE_TIME);
    assert_eq!(fading_layers(&runtime), Vec::<f32>::new());

    connector.emit(PlaybackEvent::Progress {
        position: Duration::from_millis(NEXT_WORD_LINE_START),
    });
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    runtime.frame(SWEEP_FRAME);

    assert_eq!(highlighted(&runtime), Some(1));
    assert_ne!(fading_layers(&runtime), Vec::<f32>::new());
    run_for(&mut runtime, SETTLE_TIME);
    assert_eq!(fading_layers(&runtime), Vec::<f32>::new());
}

#[test]
fn lyrics_get_bigger_in_a_wide_window() {
    let (mut runtime, _executor, _connector) = lyrics_open(Some(synced()));
    let line_height = |runtime: &Runtime<Shell>| {
        let Some(([_, _, _, height], _)) = runtime.presented(&lyrics_line(0)) else {
            unreachable!("the first line is on screen");
        };
        height
    };
    let usual = line_height(&runtime);

    runtime.set_viewport(WIDE_WINDOW, 1.0);
    settle(&mut runtime);

    assert!(line_height(&runtime) > usual * NOTICEABLE_GROWTH);
}
