use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use loom_domain::{LyricLine, PlaybackState, SungText};
use rune::{Color, ColorSpan, El, Tx, el};

use super::{CURRENT_OPACITY, LineStyle, Player, UNSUNG_OPACITY, line_text};
use crate::shell::Shell;

const RESYNC_DRIFT: f64 = 0.3;
const DRIFT_CORRECTION: f64 = 0.2;
const MAX_LEAD: f64 = 0.5;
const WHOLE_WORD: f32 = 1.0;

#[derive(Debug, Clone, Copy)]
struct Anchor {
    reported: Duration,
    position: f64,
    clock: f64,
}

#[derive(Debug, Default)]
pub(super) struct SungClock {
    anchor: Option<Anchor>,
    shown: f64,
}

impl SungClock {
    fn advance(&mut self, reported: Duration, clock: f64) -> Duration {
        let target = reported.as_secs_f64();
        let resync = Anchor {
            reported,
            position: target,
            clock,
        };
        let anchor = match self.anchor {
            None if (self.shown - target).abs() <= RESYNC_DRIFT => Anchor {
                position: self.shown,
                ..resync
            },
            None => {
                self.shown = target;
                resync
            }
            Some(anchor) if anchor.reported == reported => anchor,
            Some(anchor) => {
                let predicted = anchor.position + (clock - anchor.clock).min(MAX_LEAD);
                let drift = target - predicted;
                if drift.abs() > RESYNC_DRIFT {
                    self.shown = target;
                    resync
                } else {
                    Anchor {
                        position: predicted + drift * DRIFT_CORRECTION,
                        ..resync
                    }
                }
            }
        };
        self.anchor = Some(anchor);
        let position = anchor.position + (clock - anchor.clock).clamp(0.0, MAX_LEAD);
        self.shown = self.shown.max(position);
        Duration::try_from_secs_f64(self.shown).unwrap_or(reported)
    }

    fn hold(&mut self, reported: Duration) -> Duration {
        self.anchor = None;
        if (self.shown - reported.as_secs_f64()).abs() > RESYNC_DRIFT {
            self.shown = reported.as_secs_f64();
        }
        Duration::try_from_secs_f64(self.shown).unwrap_or(reported)
    }
}

impl Player {
    fn sung_line(&self) -> Option<&LyricLine> {
        self.synced_lyrics()?.lines().get(self.lyrics_view.line?)
    }

    fn sweeps_lyrics(&self) -> bool {
        self.lyrics_shown() && self.sung_line().is_some_and(|line| !line.words.is_empty())
    }

    fn sings(&self) -> bool {
        self.state == PlaybackState::Playing
            && !self.is_waiting_for_requested()
            && !self.stream_status.health.is_disrupted()
    }
}

impl Shell {
    pub(in crate::shell::player_bar) fn sweeps_lyrics(&self) -> bool {
        self.browser()
            .and_then(|browser| browser.player.as_ref())
            .is_some_and(Player::sweeps_lyrics)
    }

    pub(in crate::shell) fn sweep_lyrics(&mut self, clock: f64, tx: &mut Tx) {
        let reduced = self.motion_reduced.get();
        let Some(player) = self.player_mut().filter(|player| player.sweeps_lyrics()) else {
            return;
        };
        let sings = player.sings();
        let reported = player.position;
        let position = if sings {
            player.lyrics_view.clock.advance(reported, clock)
        } else {
            player.lyrics_view.clock.hold(reported)
        };
        let Some(line) = player.sung_line() else {
            return;
        };
        let unfinished = line.words.last().is_some_and(|word| position < word.end);
        let sung = line.sung_at(position).map(|sung| match sung {
            SungText::During { word, .. } if reduced => SungText::During {
                word,
                share: WHOLE_WORD,
            },
            sung => sung,
        });
        if sings && unfinished && !reduced {
            tx.wake_after(Duration::ZERO);
        }
        if player.lyrics_view.sung != sung {
            player.lyrics_view.sung = sung;
            tx.invalidate_region(player.lyrics_view.region.token());
        }
    }

    pub(super) fn sung_line(&self, index: usize, style: &LineStyle) -> El {
        let Some((player, line)) = self
            .browser()
            .and_then(|browser| browser.player.as_ref())
            .and_then(|player| {
                let line = player.synced_lyrics()?.lines().get(index)?;
                Some((player, line))
            })
        else {
            return el();
        };
        let sung = player
            .lyrics_view
            .sung
            .clone()
            .or_else(|| line.sung_at(player.position));
        let element = line_text(line, style);
        match sung {
            Some(sung) => {
                element.color_spans_shared(Rc::from(spans(&line.text, &sung, style.color)))
            }
            None => element,
        }
    }
}

fn spans(text: &str, sung: &SungText, color: Color) -> Vec<ColorSpan> {
    let (word, share) = match sung {
        SungText::UpTo(end) => (*end..*end, WHOLE_WORD),
        SungText::During { word, share } => (word.clone(), *share),
    };
    let rest = word.end..text.len();
    let letters = text.get(word.clone()).unwrap_or_default();
    let count = u16::try_from(letters.chars().count()).unwrap_or(u16::MAX);
    let mut reached = f32::from(count) * share;
    let mut spans = Vec::new();
    for (at, letter) in letters.char_indices() {
        let start = word.start + at;
        let lit = reached.clamp(0.0, WHOLE_WORD);
        reached -= WHOLE_WORD;
        spans.extend(span(start..start + letter.len_utf8(), lit, color));
    }
    spans.extend(span(rest, 0.0, color));
    spans
}

fn span(range: Range<usize>, lit: f32, color: Color) -> Option<ColorSpan> {
    if range.is_empty() || lit >= WHOLE_WORD {
        return None;
    }
    let opacity = UNSUNG_OPACITY + (CURRENT_OPACITY - UNSUNG_OPACITY) * lit;
    Some(ColorSpan::new(
        u32::try_from(range.start).ok()?,
        u32::try_from(range.end).ok()?,
        color.alpha(color.a * opacity),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 1.0 / 60.0;
    const TOLERANCE: f64 = 1e-6;
    const WHITE: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };

    fn millis(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    fn painted(text: &str, sung: &SungText) -> Vec<(u32, u32, f32)> {
        spans(text, sung, WHITE)
            .into_iter()
            .map(|span| (span.start, span.end, span.color.a))
            .collect()
    }

    #[test]
    fn letters_light_up_one_after_another() {
        let sung = SungText::During {
            word: 0..5,
            share: 0.5,
        };

        let half = UNSUNG_OPACITY + (CURRENT_OPACITY - UNSUNG_OPACITY) / 2.0;
        assert_eq!(
            painted("Ñand ú", &sung),
            [
                (3, 4, UNSUNG_OPACITY),
                (4, 5, UNSUNG_OPACITY),
                (5, 8, UNSUNG_OPACITY)
            ]
        );
        let sung = SungText::During {
            word: 0..4,
            share: 0.625,
        };
        assert_eq!(
            painted("Both sides", &sung),
            [
                (2, 3, half),
                (3, 4, UNSUNG_OPACITY),
                (4, 10, UNSUNG_OPACITY)
            ]
        );
    }

    #[test]
    fn a_finished_line_needs_no_spans() {
        assert_eq!(painted("Both", &SungText::UpTo(4)), []);
        assert_eq!(
            painted("Both", &SungText::UpTo(0)),
            [(0, 4, UNSUNG_OPACITY)]
        );
    }

    #[test]
    fn the_clock_runs_between_reports_without_stepping_back() {
        let mut clock = SungClock::default();
        let mut now = 0.0;
        let mut last = Duration::ZERO;
        for report in 0..10_u64 {
            let jitter = if report % 2 == 0 { 30 } else { 0 };
            for _ in 0..6 {
                let shown = clock.advance(millis(10_000 + report * 100 - jitter), now);
                assert!(shown >= last, "{shown:?} is before {last:?}");
                last = shown;
                now += FRAME;
            }
        }
        assert!(
            (last.as_secs_f64() - (9.97 + now - FRAME)).abs() < 0.05,
            "{last:?} after {now}"
        );
    }

    #[test]
    fn the_clock_stops_when_reports_stop() {
        let mut clock = SungClock::default();
        clock.advance(millis(1_000), 0.0);

        let stalled = clock.advance(millis(1_000), 30.0);

        assert!((stalled.as_secs_f64() - (1.0 + MAX_LEAD)).abs() < TOLERANCE);
    }

    #[test]
    fn the_clock_jumps_to_a_seek_in_both_directions() {
        let mut clock = SungClock::default();
        clock.advance(millis(20_000), 0.0);

        assert_eq!(clock.advance(millis(5_000), FRAME), millis(5_000));
        assert_eq!(clock.advance(millis(40_000), 2.0 * FRAME), millis(40_000));
        assert_eq!(clock.hold(millis(3_000)), millis(3_000));
    }

    #[test]
    fn pausing_keeps_the_letters_already_lit() {
        let mut clock = SungClock::default();
        clock.advance(millis(1_000), 0.0);
        let shown = clock.advance(millis(1_000), 0.08);

        assert_eq!(clock.hold(millis(1_000)), shown);
        assert_eq!(clock.advance(millis(1_000), 9.0), shown);
    }
}
