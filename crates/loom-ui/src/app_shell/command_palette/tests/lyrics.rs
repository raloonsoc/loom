use std::sync::Arc;
use std::time::Duration;

use gpui_kit as gpui;
use gpui_kit::TestAppContext;
use loom_audio::Command;
use loom_domain::{LyricLine, Lyrics, LyricsOffset, SyncedLyrics};

use super::{Opened, search_for, shows};
use crate::app_shell::command_palette::entries::Filter;
use crate::app_shell::command_palette::rows::LYRICS_ROW_PREFIX;
use crate::app_shell::player_bar::tests::start_first_track_from;
use crate::app_shell::test_support::{FakeConnector, FakeLibrary};
use crate::keymap::NEXT_FILTER_KEYS;

const THIRD_LINE_START: Duration = Duration::from_millis(12_500);
const LINES: [(&str, Duration); 4] = [
    ("I've looked at clouds from both sides now", Duration::ZERO),
    ("From up and down and still somehow", Duration::from_secs(5)),
    ("It's cloud illusions I recall", THIRD_LINE_START),
    ("I really don't know clouds at all", Duration::from_secs(18)),
];
const THIRD_LINE_WORD: &str = "illusions";
const MISSING_WORD: &str = "tambourine";

fn synced() -> Lyrics {
    Lyrics::Synced(SyncedLyrics::new(
        LINES
            .iter()
            .map(|(text, start)| LyricLine {
                start: *start,
                text: (*text).to_owned(),
            })
            .collect(),
        LyricsOffset::default(),
    ))
}

fn played_with_lyrics(cx: &mut TestAppContext) -> Option<Opened> {
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_lyrics(
        synced(),
    )));
    let (opened, _bar) = start_first_track_from(cx, connector)?;
    Some(Opened::from(opened))
}

fn first_lyrics_time(opened: &Opened, cx: &TestAppContext) -> Option<Duration> {
    let palette = opened.palette(cx)?;
    cx.read(|cx| {
        palette
            .read(cx)
            .found()
            .and_then(|found| found.lyrics.first())
            .and_then(|found| found.first)
    })
}

#[gpui::test]
fn a_word_from_a_played_songs_third_line_plays_it_from_that_line(cx: &mut TestAppContext) {
    let opened = played_with_lyrics(cx);
    assert!(opened.is_some(), "a song with lyrics plays");
    let Some(opened) = opened else { return };

    assert!(search_for(&opened, cx, THIRD_LINE_WORD).is_some());

    assert!(shows(&opened, cx, (LYRICS_ROW_PREFIX, 0_usize)));
    assert_eq!(first_lyrics_time(&opened, cx), Some(THIRD_LINE_START));

    while opened
        .palette(cx)
        .map(|palette| cx.read(|cx| palette.read(cx).filter))
        .is_some_and(|filter| filter != Filter::Lyrics)
    {
        assert!(opened.press(cx, NEXT_FILTER_KEYS).is_some());
    }
    let before = opened.connector.player.commands().len();
    assert!(opened.press(cx, "enter").is_some());

    let sent = opened.connector.player.commands().split_off(before);
    assert!(
        matches!(
            sent.as_slice(),
            [Command::Play(_), Command::Seek(start)] if *start == THIRD_LINE_START
        ),
        "{sent:?} plays the song from the third line"
    );
}

#[gpui::test]
fn a_word_in_no_kept_lyrics_shows_no_lyrics_section(cx: &mut TestAppContext) {
    let opened = played_with_lyrics(cx);
    assert!(opened.is_some(), "a song with lyrics plays");
    let Some(opened) = opened else { return };

    assert!(search_for(&opened, cx, MISSING_WORD).is_some());

    assert!(!shows(&opened, cx, (LYRICS_ROW_PREFIX, 0_usize)));
    assert!(!shows(&opened, cx, Filter::Lyrics.chip_id()));
}
