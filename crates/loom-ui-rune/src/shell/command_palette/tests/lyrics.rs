use std::time::Duration;

use loom_audio::Command;
use loom_domain::{LyricLine, Lyrics, LyricsOffset, SyncedLyrics};
use rune::{Key, Mods};

use super::super::entries::Filter;
use super::super::rows::LYRICS_ROW_PREFIX;
use super::{open_with_connector, palette, press, search_for, shows, start_playing};
use crate::LyricsIndex;
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::shell::Shell;
use crate::shell::test_support::require_fixture;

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

fn played_with_lyrics() -> Option<super::Opened> {
    let mut opened = open_with_connector(FakeConnector::with_library(
        FakeLibrary::with_lyrics(synced()),
    ));
    let tracks = start_playing(&mut opened);
    let Some(track) = tracks.first().cloned() else {
        unreachable!("the fixture album has a track");
    };
    require_fixture(opened.2.lyrics.keep(&track, &synced()).ok());
    Some(opened)
}

fn first_lyrics_time(runtime: &rune::Runtime<Shell>) -> Option<Duration> {
    palette(runtime)?
        .found()?
        .lyrics
        .first()?
        .first
}

#[test]
fn a_word_from_a_played_songs_third_line_plays_it_from_that_line() {
    let Some(mut opened) = played_with_lyrics() else {
        unreachable!("a song with lyrics is prepared");
    };

    search_for(&mut opened, THIRD_LINE_WORD);

    assert!(shows(&mut opened.0, &format!("{LYRICS_ROW_PREFIX}-0")));
    assert_eq!(first_lyrics_time(&opened.0), Some(THIRD_LINE_START));

    while palette(&opened.0).is_some_and(|palette| palette.filter != Filter::Lyrics) {
        press(&mut opened.0, Key::Tab, Mods::NONE);
    }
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
fn a_word_in_no_kept_lyrics_shows_no_lyrics_section() {
    let Some(mut opened) = played_with_lyrics() else {
        unreachable!("a song with lyrics is prepared");
    };

    search_for(&mut opened, MISSING_WORD);

    assert!(!shows(&mut opened.0, &format!("{LYRICS_ROW_PREFIX}-0")));
    assert!(!shows(&mut opened.0, Filter::Lyrics.chip_id()));
}
