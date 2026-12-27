use std::time::Duration;

use loom_domain::{LyricLine, Lyrics, LyricsOffset, SyncedLyrics, WordCue};
use serde::Deserialize;

const UNKNOWN_LANGUAGES: [&str; 2] = ["und", "xxx"];
const LINE_BREAK: &str = "\n";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LyricsListPayload {
    #[serde(default)]
    lyrics_list: LyricsList,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LyricsList {
    #[serde(default)]
    structured_lyrics: Vec<StructuredLyricsPayload>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
enum LyricsKind {
    #[default]
    Main,
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StructuredLyricsPayload {
    #[serde(default)]
    kind: LyricsKind,
    lang: Option<String>,
    #[serde(default)]
    synced: bool,
    #[serde(default)]
    offset: i64,
    #[serde(default)]
    line: Vec<LinePayload>,
    #[serde(default)]
    cue_line: Vec<CueLinePayload>,
}

#[derive(Debug, Deserialize)]
struct LinePayload {
    start: Option<u64>,
    value: String,
}

#[derive(Debug, Deserialize)]
struct CueLinePayload {
    index: usize,
    value: String,
    #[serde(default)]
    cue: Vec<CuePayload>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CuePayload {
    start: u64,
    end: Option<u64>,
    byte_start: usize,
    byte_end: usize,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ClassicLyricsPayload {
    lyrics: Option<ClassicLyrics>,
}

#[derive(Debug, Deserialize)]
struct ClassicLyrics {
    value: Option<String>,
}

impl LyricsListPayload {
    pub(crate) fn into_lyrics(self) -> Option<Lyrics> {
        let mut entries = self.lyrics_list.structured_lyrics;
        entries.retain(|entry| entry.kind == LyricsKind::Main);
        let chosen = entries
            .iter()
            .position(|entry| entry.synced)
            .unwrap_or_default();
        entries.into_iter().nth(chosen)?.into_lyrics()
    }
}

impl StructuredLyricsPayload {
    fn into_lyrics(self) -> Option<Lyrics> {
        if !self.synced {
            let text = self
                .line
                .into_iter()
                .map(|line| line.value)
                .collect::<Vec<_>>()
                .join(LINE_BREAK);
            let text = text.trim();
            return (!text.is_empty()).then(|| Lyrics::Plain(text.to_owned()));
        }
        let lines = self
            .line
            .into_iter()
            .enumerate()
            .filter_map(|(index, line)| {
                let start = Duration::from_millis(line.start?);
                let cues = self
                    .cue_line
                    .iter()
                    .filter(|cue_line| cue_line.index == index)
                    .find_map(|cue_line| cue_line.cues_in(&line.value))
                    .unwrap_or_default();
                Some(LyricLine::new(start, line.value).with_cues(&cues))
            })
            .collect::<Vec<_>>();
        if lines.is_empty() {
            return None;
        }
        let mut lyrics = SyncedLyrics::new(lines, LyricsOffset(self.offset));
        lyrics.language = self
            .lang
            .filter(|lang| !UNKNOWN_LANGUAGES.contains(&lang.as_str()));
        Some(Lyrics::Synced(lyrics))
    }
}

impl CueLinePayload {
    fn cues_in(&self, line: &str) -> Option<Vec<WordCue>> {
        let shift = line.find(&self.value)?;
        self.cue
            .iter()
            .map(|cue| {
                let start = shift.checked_add(cue.byte_start)?;
                let end = shift.checked_add(cue.byte_end)?.checked_add(1)?;
                Some(WordCue {
                    start: Duration::from_millis(cue.start),
                    end: cue.end.map(Duration::from_millis),
                    text: start..end,
                })
            })
            .collect()
    }
}

impl ClassicLyricsPayload {
    pub(crate) fn into_lyrics(self) -> Option<Lyrics> {
        self.lyrics?.value?.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use loom_domain::{LyricLine, LyricWord, Lyrics, LyricsOffset, SyncedLyrics};

    use super::{ClassicLyricsPayload, LyricsListPayload};
    use crate::{SubsonicError, parse_response};

    const NAVIDROME: &str =
        include_str!("../../tests/fixtures/navidrome_get_lyrics_by_song_id.json");
    const NAVIDROME_ENHANCED: &str =
        include_str!("../../tests/fixtures/navidrome_get_lyrics_by_song_id_enhanced.json");
    const NAVIDROME_EMPTY: &str =
        include_str!("../../tests/fixtures/navidrome_get_lyrics_by_song_id_empty.json");
    const GONIC: &str = include_str!("../../tests/fixtures/gonic_get_lyrics.json");
    const CLASSIC_EMPTY: &str = include_str!("../../tests/fixtures/subsonic_get_lyrics_empty.json");
    const UNSYNCED_ONLY: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","lyricsList":{"structuredLyrics":[{"lang":"xxx","synced":false,"line":[{"value":"First"},{"value":"Second"}]}]}}}"#;
    const CLASSIC_LRC: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","lyrics":{"value":"[ar:Joni Mitchell]\n[00:01.00]First"}}}"#;

    fn line(millis: u64, text: &str) -> LyricLine {
        LyricLine::new(Duration::from_millis(millis), text)
    }

    #[test]
    fn prefers_the_synced_navidrome_lyrics_and_applies_their_offset() -> Result<(), SubsonicError> {
        let lyrics = parse_response::<LyricsListPayload>(NAVIDROME)?.into_lyrics();

        let mut expected = SyncedLyrics::new(
            vec![
                line(0, "I am on a lonely road and I am traveling"),
                line(2_000, "Traveling, traveling, traveling"),
                line(3_001, "Looking for something, what can it be"),
            ],
            LyricsOffset(-100),
        );
        expected.language = Some("eng".to_owned());
        assert_eq!(lyrics, Some(Lyrics::Synced(expected)));

        Ok(())
    }

    #[test]
    fn unsynced_structured_lyrics_are_plain_text_without_a_language() -> Result<(), SubsonicError> {
        let lyrics = parse_response::<LyricsListPayload>(UNSYNCED_ONLY)?.into_lyrics();

        assert_eq!(lyrics, Some(Lyrics::Plain("First\nSecond".to_owned())));

        Ok(())
    }

    #[test]
    fn an_empty_lyrics_list_means_no_lyrics() -> Result<(), SubsonicError> {
        let lyrics = parse_response::<LyricsListPayload>(NAVIDROME_EMPTY)?.into_lyrics();

        assert_eq!(lyrics, None);

        Ok(())
    }

    #[test]
    fn classic_lyrics_are_plain_text() -> Result<(), SubsonicError> {
        let lyrics = parse_response::<ClassicLyricsPayload>(GONIC)?.into_lyrics();

        assert_eq!(
            lyrics,
            Some(Lyrics::Plain(
                "I am on a lonely road and I am traveling\n\nLooking for something, what can it be"
                    .to_owned()
            ))
        );

        Ok(())
    }

    #[test]
    fn classic_lyrics_carrying_lrc_are_synced() -> Result<(), SubsonicError> {
        let lyrics = parse_response::<ClassicLyricsPayload>(CLASSIC_LRC)?.into_lyrics();

        assert_eq!(
            lyrics,
            Some(Lyrics::Synced(SyncedLyrics::new(
                vec![line(1_000, "First")],
                LyricsOffset::default()
            )))
        );

        Ok(())
    }

    #[test]
    fn empty_classic_lyrics_mean_no_lyrics() -> Result<(), SubsonicError> {
        let lyrics = parse_response::<ClassicLyricsPayload>(CLASSIC_EMPTY)?.into_lyrics();

        assert_eq!(lyrics, None);

        Ok(())
    }

    #[test]
    fn enhanced_lyrics_keep_the_main_words_with_their_times() -> Result<(), SubsonicError> {
        let lyrics = parse_response::<LyricsListPayload>(NAVIDROME_ENHANCED)?.into_lyrics();

        let Some(Lyrics::Synced(synced)) = lyrics else {
            unreachable!("the enhanced fixture is synced");
        };
        let word = |start, end, text| LyricWord {
            start: Duration::from_millis(start),
            end: Duration::from_millis(end),
            text,
        };
        assert_eq!(
            synced.lines(),
            [
                LyricLine {
                    words: vec![word(900, 1_200, 0..4), word(1_200, 1_700, 4..9)],
                    ..line(900, "Ñu sides (ooh)")
                },
                line(2_900, "No word times"),
            ]
        );

        Ok(())
    }
}
