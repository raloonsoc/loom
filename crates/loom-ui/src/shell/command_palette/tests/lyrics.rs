use std::time::Duration;

use loom_audio::Command;
use loom_domain::{LyricLine, Lyrics, LyricsOffset, SyncedLyrics};
use rune::{Key, Mods};

use super::super::entries::Filter;
use super::super::rows::LYRICS_ROW_PREFIX;
use super::{open_with_connector, palette, press, search_for, shows, start_playing};
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::shell::Shell;
use crate::shell::player_bar::{EXPAND_KEY, LYRICS_TAB_ID, SHEET_SLIDE};
use crate::shell::test_support::{click, pump, settle};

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

fn played_with_lyrics() -> super::Opened {
    let mut opened = open_with_connector(FakeConnector::with_library(FakeLibrary::with_lyrics(
        synced(),
    )));
    start_playing(&mut opened);
    opened
}

fn line_text_opacity(runtime: &rune::Runtime<Shell>, label: &str) -> Option<f32> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(label))
        .map(|element| element.opacity)
}

fn select_lyrics_filter(runtime: &mut rune::Runtime<Shell>) {
    for _ in Filter::ALL {
        if palette(runtime).is_some_and(|palette| palette.filter == Filter::Lyrics) {
            return;
        }
        press(runtime, Key::Tab, Mods::NONE);
    }
}

fn first_lyrics_time(runtime: &rune::Runtime<Shell>) -> Option<Duration> {
    palette(runtime)?.found()?.lyrics.first()?.first
}

#[test]
fn the_palette_finds_lyrics_loaded_by_the_sheet() {
    let mut opened = open_with_connector(FakeConnector::with_library(FakeLibrary::with_lyrics(
        synced(),
    )));
    start_playing(&mut opened);

    search_for(&mut opened, THIRD_LINE_WORD);

    assert!(shows(&mut opened.0, &format!("{LYRICS_ROW_PREFIX}-0")));
    assert_eq!(first_lyrics_time(&opened.0), Some(THIRD_LINE_START));
}

#[test]
fn a_word_from_a_played_songs_third_line_plays_it_from_that_line() {
    let mut opened = played_with_lyrics();

    search_for(&mut opened, THIRD_LINE_WORD);

    assert!(shows(&mut opened.0, &format!("{LYRICS_ROW_PREFIX}-0")));
    assert_eq!(first_lyrics_time(&opened.0), Some(THIRD_LINE_START));

    select_lyrics_filter(&mut opened.0);
    let before = opened.2.player.commands().len();
    press(&mut opened.0, Key::Enter, Mods::NONE);

    let mut commands = opened.2.player.commands();
    let sent = commands.split_off(before);
    assert!(
        matches!(
            sent.as_slice(),
            [Command::Play(_), Command::Seek(start)] if *start == THIRD_LINE_START
        ),
        "{sent:?} plays the song from the third line"
    );
}

#[test]
fn a_lyric_result_seek_highlights_its_line() {
    let mut opened = played_with_lyrics();
    search_for(&mut opened, THIRD_LINE_WORD);
    select_lyrics_filter(&mut opened.0);
    press(&mut opened.0, Key::Enter, Mods::NONE);

    click(&mut opened.0, EXPAND_KEY);
    opened.0.frame(SHEET_SLIDE.as_secs_f64());
    opened.1.advance(SHEET_SLIDE);
    pump(&mut opened.0, &opened.1);
    opened.0.frame(0.0);
    click(&mut opened.0, LYRICS_TAB_ID);
    pump(&mut opened.0, &opened.1);
    settle(&mut opened.0);

    let current = line_text_opacity(&opened.0, LINES[2].0);
    let first = line_text_opacity(&opened.0, LINES[0].0);
    assert!(
        current.is_some_and(|opacity| opacity > 0.9),
        "the chosen line highlights {current:?}"
    );
    assert!(
        first.is_some_and(|opacity| opacity < 0.5),
        "the first line dims {first:?}"
    );
}

#[test]
fn a_word_in_no_kept_lyrics_shows_no_lyrics_section() {
    let mut opened = played_with_lyrics();

    search_for(&mut opened, MISSING_WORD);

    assert!(!shows(&mut opened.0, &format!("{LYRICS_ROW_PREFIX}-0")));
    assert!(!shows(&mut opened.0, Filter::Lyrics.chip_id()));
}
