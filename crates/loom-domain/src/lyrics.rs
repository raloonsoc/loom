use std::str::FromStr;
use std::time::Duration;

use thiserror::Error;

mod words;

pub use words::{LyricWord, SungText, WordCue};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricLine {
    pub start: Duration,
    pub text: String,
    pub words: Vec<LyricWord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct LyricsOffset(pub i64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncedLyrics {
    lines: Vec<LyricLine>,
    pub language: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lyrics {
    Synced(SyncedLyrics),
    Plain(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the lyrics have no text")]
pub struct EmptyLyrics;

const TAG_OPEN: char = '[';
const TAG_CLOSE: char = ']';
const TAG_SEPARATOR: char = ':';
const FRACTION_SEPARATOR: char = '.';
const OFFSET_TAG: &str = "offset";
const MILLISECOND_DIGITS: usize = 3;
const SECONDS_PER_MINUTE: u64 = 60;
const MILLIS_PER_SECOND: u64 = 1_000;
const LINE_BREAK: &str = "\n";
const DECIMAL_BASE: u64 = 10;

impl SyncedLyrics {
    #[must_use]
    pub fn new(lines: Vec<LyricLine>, offset: LyricsOffset) -> Self {
        let mut lines: Vec<LyricLine> = lines
            .into_iter()
            .map(|line| LyricLine {
                start: offset.shift(line.start),
                words: line
                    .words
                    .into_iter()
                    .map(|word| word.shifted(offset))
                    .collect(),
                ..line
            })
            .collect();
        lines.sort_by_key(|line| line.start);
        Self {
            lines,
            language: None,
        }
    }

    #[must_use]
    pub fn lines(&self) -> &[LyricLine] {
        &self.lines
    }

    #[must_use]
    pub fn line_at(&self, position: Duration) -> Option<usize> {
        self.lines
            .partition_point(|line| line.start <= position)
            .checked_sub(1)
    }
}

impl LyricsOffset {
    fn shift(self, start: Duration) -> Duration {
        let amount = Duration::from_millis(self.0.unsigned_abs());
        if self.0.is_negative() {
            start.saturating_add(amount)
        } else {
            start.saturating_sub(amount)
        }
    }
}

enum Tag {
    Time(Duration),
    Offset(LyricsOffset),
    Metadata,
}

impl FromStr for Lyrics {
    type Err = EmptyLyrics;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut offset = LyricsOffset::default();
        let mut timed = Vec::new();
        let mut plain = Vec::new();

        for raw in text.lines() {
            let (tags, rest) = leading_tags(raw.trim());
            if tags.is_empty() {
                plain.push(raw.trim_end());
                continue;
            }
            let starts = tags
                .iter()
                .filter(|tag| matches!(tag, Tag::Time(_)))
                .count();
            let (text, cues) = words::parse(rest.trim());
            let cues = if starts == 1 { cues } else { Vec::new() };
            for tag in tags {
                match tag {
                    Tag::Time(start) => {
                        timed.push(LyricLine::new(start, text.as_str()).with_cues(&cues));
                    }
                    Tag::Offset(value) => offset = value,
                    Tag::Metadata => {}
                }
            }
        }

        if !timed.is_empty() {
            return Ok(Self::Synced(SyncedLyrics::new(timed, offset)));
        }
        let plain = plain.join(LINE_BREAK);
        let plain = plain.trim();
        if plain.is_empty() {
            return Err(EmptyLyrics);
        }
        Ok(Self::Plain(plain.to_owned()))
    }
}

fn leading_tags(mut line: &str) -> (Vec<Tag>, &str) {
    let mut tags = Vec::new();
    while let Some(inner) = line.strip_prefix(TAG_OPEN) {
        let Some((content, rest)) = inner.split_once(TAG_CLOSE) else {
            break;
        };
        let Some(tag) = parse_tag(content) else {
            break;
        };
        tags.push(tag);
        line = rest;
    }
    (tags, line)
}

fn parse_tag(content: &str) -> Option<Tag> {
    let (key, value) = content.split_once(TAG_SEPARATOR)?;
    if let Some(start) = parse_timestamp(key, value) {
        return Some(Tag::Time(start));
    }
    if key.trim().eq_ignore_ascii_case(OFFSET_TAG) {
        return value
            .trim()
            .parse()
            .ok()
            .map(|millis| Tag::Offset(LyricsOffset(millis)));
    }
    let is_metadata = !key.is_empty() && key.bytes().all(|byte| byte.is_ascii_alphabetic());
    is_metadata.then_some(Tag::Metadata)
}

fn parse_timestamp(minutes: &str, seconds: &str) -> Option<Duration> {
    let minutes = parse_digits(minutes)?;
    let (whole, fraction) = match seconds.split_once(FRACTION_SEPARATOR) {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (seconds, None),
    };
    let whole = parse_digits(whole)?;
    let millis = match fraction {
        Some(fraction) if fraction.len() <= MILLISECOND_DIGITS => {
            let digits = parse_digits(fraction)?;
            let missing = u32::try_from(MILLISECOND_DIGITS - fraction.len()).ok()?;
            digits.checked_mul(DECIMAL_BASE.checked_pow(missing)?)?
        }
        Some(_) => return None,
        None => 0,
    };
    let seconds = minutes
        .checked_mul(SECONDS_PER_MINUTE)?
        .checked_add(whole)?;
    Some(Duration::from_millis(
        seconds
            .checked_mul(MILLIS_PER_SECOND)?
            .checked_add(millis)?,
    ))
}

fn parse_digits(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(millis: u64, text: &str) -> LyricLine {
        LyricLine::new(Duration::from_millis(millis), text)
    }

    fn synced(text: &str) -> Vec<LyricLine> {
        match text.parse::<Lyrics>() {
            Ok(Lyrics::Synced(lyrics)) => lyrics.lines,
            Ok(Lyrics::Plain(_)) | Err(_) => Vec::new(),
        }
    }

    #[test]
    fn repeats_a_line_for_every_timestamp_it_carries() {
        let lines = synced("[00:12.50][01:30.00]Chorus line\n[00:20.00]Verse line");

        assert_eq!(
            lines,
            vec![
                line(12_500, "Chorus line"),
                line(20_000, "Verse line"),
                line(90_000, "Chorus line"),
            ]
        );
    }

    #[test]
    fn a_positive_offset_shows_every_line_half_a_second_sooner() {
        let lines = synced("[offset:+500]\n[00:01.00]First\n[00:03.25]Second");

        assert_eq!(lines, vec![line(500, "First"), line(2_750, "Second")]);
    }

    #[test]
    fn a_negative_offset_shows_lines_later_and_never_before_zero() {
        let later = synced("[offset:-250]\n[00:01.00]First");
        let clamped = synced("[offset:1500]\n[00:01.00]First");

        assert_eq!(later, vec![line(1_250, "First")]);
        assert_eq!(clamped, vec![line(0, "First")]);
    }

    #[test]
    fn reads_two_and_three_digit_fractions_and_whole_seconds() {
        let lines = synced("[00:01.5]A\n[00:02.25]B\n[00:03.125]C\n[01:04]D");

        assert_eq!(
            lines,
            vec![
                line(1_500, "A"),
                line(2_250, "B"),
                line(3_125, "C"),
                line(64_000, "D"),
            ]
        );
    }

    #[test]
    fn skips_metadata_tags_that_are_not_lyrics() {
        let lines = synced(
            "[ar:Muse]\n[ti:Hysteria]\n[al:Absolution]\n[by:someone]\n[00:00.00]It's bugging me",
        );

        assert_eq!(lines, vec![line(0, "It's bugging me")]);
    }

    #[test]
    fn sorts_lines_that_arrive_out_of_order() {
        let lines = synced("[00:09.00]Late\n[00:02.00]Early");

        assert_eq!(lines, vec![line(2_000, "Early"), line(9_000, "Late")]);
    }

    #[test]
    fn text_without_timestamps_is_plain() {
        let lyrics = "\nLet us have peace\n\nlet us have life\n".parse::<Lyrics>();

        assert_eq!(
            lyrics,
            Ok(Lyrics::Plain(
                "Let us have peace\n\nlet us have life".to_owned()
            ))
        );
    }

    #[test]
    fn blank_text_is_not_lyrics() {
        assert_eq!(" \n ".parse::<Lyrics>(), Err(EmptyLyrics));
        assert_eq!(
            "[ar:Muse]\n[ti:Hysteria]".parse::<Lyrics>(),
            Err(EmptyLyrics)
        );
    }

    #[test]
    fn building_from_lines_applies_the_offset_and_sorts() {
        let lyrics =
            SyncedLyrics::new(vec![line(3_000, "B"), line(1_000, "A")], LyricsOffset(-100));

        assert_eq!(lyrics.lines(), [line(1_100, "A"), line(3_100, "B")]);
    }

    #[test]
    fn finds_the_line_being_sung_at_a_position() {
        let lyrics = SyncedLyrics::new(
            vec![line(1_000, "A"), line(2_000, "B"), line(3_000, "C")],
            LyricsOffset::default(),
        );
        let at = |millis| lyrics.line_at(Duration::from_millis(millis));

        assert_eq!(at(500), None);
        assert_eq!(at(1_000), Some(0));
        assert_eq!(at(1_999), Some(0));
        assert_eq!(at(2_500), Some(1));
        assert_eq!(at(60_000), Some(2));
    }
}
