use rune::TextStyle;

use crate::theme::gpui_scaled_text_style;

pub(super) const MAX_LINES: usize = 3;
const WEIGHT: f32 = 700.0;
const LINE_HEIGHT: f32 = 1.04;
const TRACKING: f32 = -0.045;
const HUGE: Step = Step {
    size: 76.0,
    lines: 1,
};
const LARGE: Step = Step {
    size: 56.0,
    lines: 2,
};
const SMALLEST: Step = Step {
    size: 44.0,
    lines: MAX_LINES,
};
const NARROWING: f32 = 0.02;
const NARROWING_STEPS: u8 = 30;
const CAPITAL: f32 = 0.74;
const SMALL_LETTER: f32 = 0.61;
const WIDE_LETTER: f32 = 0.94;
const THIN_LETTER: f32 = 0.40;
const DIGIT: f32 = 0.67;
const SPACE: f32 = 0.27;
const IDEOGRAM: f32 = 1.05;

#[derive(Debug, Clone, Copy)]
struct Step {
    size: f32,
    lines: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TitleSize {
    size: f32,
    lines: usize,
    pub(super) width: f32,
}

impl TitleSize {
    pub(super) fn fitting(title: &str, width: f32) -> Self {
        Self::first_that_fits(&[HUGE, LARGE], title, width)
    }

    pub(super) fn smaller(title: &str, width: f32) -> Self {
        Self::first_that_fits(&[LARGE], title, width)
    }

    fn first_that_fits(steps: &[Step], title: &str, width: f32) -> Self {
        for step in steps {
            let lines = lines(title, width / step.size);
            if lines <= step.lines {
                return Self::balanced(title, step.size, lines, width);
            }
        }
        let lines = lines(title, width / SMALLEST.size);
        if lines > SMALLEST.lines {
            return Self {
                size: SMALLEST.size,
                lines: SMALLEST.lines,
                width,
            };
        }
        Self::balanced(title, SMALLEST.size, lines, width)
    }

    fn balanced(title: &str, size: f32, count: usize, width: f32) -> Self {
        let narrowest = if count > 1 {
            (0..NARROWING_STEPS)
                .map(|step| width * (1.0 - f32::from(step) * NARROWING))
                .take_while(|&narrower| lines(title, narrower / size) == count)
                .last()
                .unwrap_or(width)
        } else {
            width
        };
        Self {
            size,
            lines: count,
            width: narrowest,
        }
    }

    pub(super) fn style(self, scale: f32) -> TextStyle {
        gpui_scaled_text_style(self.size, WEIGHT, LINE_HEIGHT, scale).tracking(self.size * TRACKING)
    }

    pub(super) fn height(self, scale: f32) -> f32 {
        std::iter::repeat_n(self.style(scale).line_px(), self.lines).sum()
    }
}

fn lines(title: &str, room: f32) -> usize {
    let mut lines = 1;
    let mut filled = 0.0;
    for word in title.split_whitespace() {
        let word: f32 = word.chars().map(advance).sum();
        let joined = if filled > 0.0 {
            filled + SPACE + word
        } else {
            word
        };
        if joined <= room {
            filled = joined;
            continue;
        }
        if filled > 0.0 {
            lines += 1;
        }
        filled = word;
        while filled > room && lines <= MAX_LINES {
            lines += 1;
            filled -= room;
        }
    }
    lines
}

fn advance(letter: char) -> f32 {
    let drawn = match letter {
        'm' | 'w' | 'M' | 'W' | '&' | '@' | '%' => WIDE_LETTER,
        'i' | 'j' | 'l' | 't' | 'f' | 'r' | 'I' => THIN_LETTER,
        _ if letter.is_ascii_digit() => DIGIT,
        _ if letter.is_uppercase() => CAPITAL,
        _ if letter.is_lowercase() => SMALL_LETTER,
        _ if letter.is_ascii() => THIN_LETTER.max(SMALL_LETTER),
        _ => IDEOGRAM,
    };
    drawn + TRACKING
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: f32 = 620.0;

    fn size(title: &str) -> (f32, usize) {
        let fitting = TitleSize::fitting(title, ROOM);
        (fitting.size, fitting.lines)
    }

    #[test]
    fn a_short_title_is_huge_and_a_longer_one_steps_down() {
        assert_eq!(size("Rosa&Rojo"), (HUGE.size, 1));
        assert_eq!(size("DeBÍ TiRAR MáS FOToS"), (LARGE.size, 2));
        assert_eq!(
            size("The Rise and Fall of Ziggy Stardust and the Spiders from Mars"),
            (SMALLEST.size, 3)
        );
    }

    #[test]
    fn a_title_never_plans_more_than_three_lines() {
        assert_eq!(size(&"endless ".repeat(80)), (SMALLEST.size, MAX_LINES));
        assert_eq!(size(&"a".repeat(400)), (SMALLEST.size, MAX_LINES));
        assert_eq!(size("愛".repeat(60).as_str()), (SMALLEST.size, MAX_LINES));
    }

    #[test]
    fn the_last_line_never_holds_a_lonely_word() {
        let title = "The Rise and Fall of Ziggy Stardust and the Spiders from Mars";
        let fitting = TitleSize::fitting(title, ROOM);
        assert!(fitting.width < ROOM - 40.0, "{fitting:?}");
        assert_eq!(
            super::lines(title, fitting.width / fitting.size),
            fitting.lines
        );
        let short = TitleSize::fitting("Blue", ROOM);
        assert_eq!(short.width.to_bits(), ROOM.to_bits());
    }

    #[test]
    fn an_empty_title_takes_one_line() {
        assert_eq!(size(""), (HUGE.size, 1));
    }

    #[test]
    fn less_room_never_makes_the_title_bigger() {
        for title in ["Blue", "Album 00000", "A Night at the Opera"] {
            let mut before = f32::INFINITY;
            for width in [1200.0, 620.0, 400.0, 240.0, 90.0] {
                let fitting = TitleSize::fitting(title, width);
                assert!(fitting.size <= before, "{title} {width}");
                before = fitting.size;
            }
        }
    }
}
