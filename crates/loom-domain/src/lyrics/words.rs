use std::ops::Range;
use std::time::Duration;

use super::{LyricLine, LyricsOffset, TAG_SEPARATOR, parse_timestamp};

const LAST_WORD: Duration = Duration::from_secs(1);
const CUE_OPEN: char = '<';
const CUE_CLOSE: char = '>';

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordCue {
    pub start: Duration,
    pub end: Option<Duration>,
    pub text: Range<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricWord {
    pub start: Duration,
    pub end: Duration,
    pub text: Range<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SungText {
    UpTo(usize),
    During { word: Range<usize>, share: f32 },
}

impl LyricWord {
    pub(super) fn shifted(self, offset: LyricsOffset) -> Self {
        Self {
            start: offset.shift(self.start),
            end: offset.shift(self.end),
            ..self
        }
    }
}

impl LyricLine {
    #[must_use]
    pub fn new(start: Duration, text: impl Into<String>) -> Self {
        Self {
            start,
            text: text.into(),
            words: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_cues(mut self, cues: &[WordCue]) -> Self {
        let in_text = cues
            .iter()
            .all(|cue| !cue.text.is_empty() && self.text.get(cue.text.clone()).is_some());
        let in_order = cues
            .windows(2)
            .all(|pair| pair[0].start <= pair[1].start && pair[0].text.end <= pair[1].text.start);
        if !in_text || !in_order {
            return self;
        }
        let following = cues.iter().skip(1).map(|cue| Some(cue.start));
        self.words = cues
            .iter()
            .zip(following.chain([None]))
            .map(|(cue, next)| LyricWord {
                start: cue.start,
                end: cue
                    .end
                    .or(next)
                    .unwrap_or_else(|| cue.start.saturating_add(LAST_WORD))
                    .max(cue.start),
                text: cue.text.clone(),
            })
            .collect();
        self
    }

    #[must_use]
    pub fn sung_at(&self, position: Duration) -> Option<SungText> {
        let last = self.words.last()?;
        if position >= last.end {
            return Some(SungText::UpTo(self.text.len()));
        }
        let started = self.words.partition_point(|word| word.start <= position);
        let Some(word) = started
            .checked_sub(1)
            .and_then(|index| self.words.get(index))
        else {
            return Some(SungText::UpTo(0));
        };
        if position >= word.end {
            return Some(SungText::UpTo(word.text.end));
        }
        let elapsed = position.saturating_sub(word.start);
        let length = word.end.saturating_sub(word.start);
        Some(SungText::During {
            word: word.text.clone(),
            share: elapsed.div_duration_f32(length),
        })
    }
}

pub(super) fn parse(line: &str) -> (String, Vec<WordCue>) {
    let mut text = String::with_capacity(line.len());
    let mut cues: Vec<WordCue> = Vec::new();
    let mut open: Option<Duration> = None;
    let mut rest = line;
    loop {
        let tag = next_cue(rest);
        let segment = tag.as_ref().map_or(rest, |tag| &rest[..tag.at]);
        let start = push_segment(&mut text, segment);
        let end = text.trim_end().len();
        if let Some(word_start) = open.filter(|_| start < end) {
            cues.push(WordCue {
                start: word_start,
                end: tag.as_ref().map(|tag| tag.time),
                text: start..end,
            });
        }
        let Some(tag) = tag else {
            break;
        };
        open = Some(tag.time);
        rest = tag.rest;
    }
    text.truncate(text.trim_end().len());
    (text, cues)
}

fn push_segment(text: &mut String, segment: &str) -> usize {
    let segment = if text.is_empty() || text.ends_with(char::is_whitespace) {
        segment.trim_start()
    } else {
        segment
    };
    let start = text.len() + (segment.len() - segment.trim_start().len());
    text.push_str(segment);
    start
}

struct Cue<'a> {
    at: usize,
    time: Duration,
    rest: &'a str,
}

fn next_cue(line: &str) -> Option<Cue<'_>> {
    line.match_indices(CUE_OPEN).find_map(|(at, open)| {
        let (content, rest) = line[at + open.len()..].split_once(CUE_CLOSE)?;
        let (minutes, seconds) = content.split_once(TAG_SEPARATOR)?;
        let time = parse_timestamp(minutes, seconds)?;
        Some(Cue { at, time, rest })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Lyrics, SyncedLyrics};

    fn millis(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    fn cue(start: u64, end: Option<u64>, text: Range<usize>) -> WordCue {
        WordCue {
            start: millis(start),
            end: end.map(millis),
            text,
        }
    }

    fn word(start: u64, end: u64, text: Range<usize>) -> LyricWord {
        LyricWord {
            start: millis(start),
            end: millis(end),
            text,
        }
    }

    fn first_line(text: &str) -> Option<LyricLine> {
        match text.parse::<Lyrics>() {
            Ok(Lyrics::Synced(synced)) => synced.lines().first().cloned(),
            Ok(Lyrics::Plain(_)) | Err(_) => None,
        }
    }

    #[test]
    fn enhanced_lrc_times_every_word_and_leaves_clean_text() {
        let compact = first_line("[00:01.00]<00:01.00>Both <00:01.50>sides<00:02.25>");
        let spaced = first_line("[00:01.00] <00:01.00> Both <00:01.50> sides <00:02.25>");

        let expected = LyricLine {
            start: millis(1_000),
            text: "Both sides".to_owned(),
            words: vec![word(1_000, 1_500, 0..4), word(1_500, 2_250, 5..10)],
        };
        assert_eq!(compact, Some(expected.clone()));
        assert_eq!(spaced, Some(expected));
    }

    #[test]
    fn enhanced_lrc_times_syllables_inside_a_word() {
        let line = first_line("[00:01.00]<00:01.00>To<00:01.20>day<00:01.90>");

        assert_eq!(
            line.map(|line| (line.text, line.words)),
            Some((
                "Today".to_owned(),
                vec![word(1_000, 1_200, 0..2), word(1_200, 1_900, 2..5)]
            ))
        );
    }

    #[test]
    fn angle_brackets_that_are_not_times_stay_in_the_text() {
        let line = first_line("[00:01.00]I <3 you <a:b>");

        assert_eq!(line, Some(LyricLine::new(millis(1_000), "I <3 you <a:b>")));
    }

    #[test]
    fn a_repeated_line_drops_word_times_that_fit_only_one_repeat() {
        let line = first_line("[00:01.00][00:30.00]<00:01.00>Both <00:01.50>sides");

        assert_eq!(line, Some(LyricLine::new(millis(1_000), "Both sides")));
    }

    #[test]
    fn a_word_without_an_end_lasts_until_the_next_one() {
        let line = LyricLine::new(millis(0), "Both sides")
            .with_cues(&[cue(0, None, 0..4), cue(700, None, 5..10)]);

        assert_eq!(line.words, [word(0, 700, 0..4), word(700, 1_700, 5..10)]);
    }

    #[test]
    fn cues_that_do_not_fit_the_text_are_ignored() {
        let line = LyricLine::new(millis(0), "Ñu");

        for cues in [
            vec![cue(0, None, 0..9)],
            vec![cue(0, None, 0..1)],
            vec![cue(0, None, 2..2)],
            vec![cue(0, None, 2..3), cue(10, None, 0..2)],
            vec![cue(10, None, 0..2), cue(0, None, 2..3)],
        ] {
            assert_eq!(line.clone().with_cues(&cues).words, []);
        }
    }

    #[test]
    fn the_sung_text_advances_through_words_and_waits_in_gaps() {
        let line = LyricLine::new(millis(1_000), "Both sides (now)").with_cues(&[
            cue(1_000, Some(1_400), 0..4),
            cue(2_000, Some(2_400), 5..10),
        ]);

        assert_eq!(line.sung_at(millis(500)), Some(SungText::UpTo(0)));
        assert_eq!(
            line.sung_at(millis(1_100)),
            Some(SungText::During {
                word: 0..4,
                share: 0.25
            })
        );
        assert_eq!(line.sung_at(millis(1_700)), Some(SungText::UpTo(4)));
        assert_eq!(
            line.sung_at(millis(2_400)),
            Some(SungText::UpTo(line.text.len()))
        );
    }

    #[test]
    fn a_line_without_word_times_has_no_sung_text() {
        assert_eq!(
            LyricLine::new(millis(0), "Both sides").sung_at(millis(10)),
            None
        );
    }

    #[test]
    fn the_offset_moves_the_words_with_their_line() {
        let line =
            LyricLine::new(millis(1_000), "Both").with_cues(&[cue(1_000, Some(1_400), 0..4)]);

        let lyrics = SyncedLyrics::new(vec![line], LyricsOffset(200));

        assert_eq!(
            lyrics.lines().first().map(|line| line.words.clone()),
            Some(vec![word(800, 1_200, 0..4)])
        );
    }
}
