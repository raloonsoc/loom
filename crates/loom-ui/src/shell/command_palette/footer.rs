use std::time::Duration;

use loom_domain::TrackCount;
use rune::{El, Spring, row, text};

use super::CommandPalette;
use crate::theme::gpui_text_style;
use crate::{ActiveTheme, Palette};

pub(in crate::shell) const STATS_ID: &str = "palette-stats";
const FOOTER_ID: &str = "palette-footer";
const HINTS: [(&str, &str); 4] = [
    ("↑↓", "NAVIGATE"),
    ("↵", "OPEN"),
    ("TAB", "FILTER"),
    ("ESC", "CLOSE"),
];
const TRACKS_SUFFIX: &str = "TRACKS";
const MILLISECONDS_SUFFIX: &str = "MS";
const STATS_SEPARATOR: &str = " · ";
const THOUSANDS_SEPARATOR: char = ',';
const DIGIT_GROUP: usize = 3;

const FOOTER_PADDING_X: f32 = 10.0;
const FOOTER_PADDING_TOP: f32 = 8.0;
const FOOTER_GAP: f32 = 12.0;
const KEY_GAP: f32 = 4.0;
const FOOTER_SIZE: f32 = 10.0;
const FOOTER_WEIGHT: f32 = 400.0;

fn group_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / DIGIT_GROUP);
    for (position, digit) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position).is_multiple_of(DIGIT_GROUP) {
            grouped.push(THOUSANDS_SEPARATOR);
        }
        grouped.push(digit);
    }
    grouped
}

pub(super) fn stats_label(count: Option<TrackCount>, latency: Option<Duration>) -> Option<String> {
    let count = count.map(|count| format!("{} {TRACKS_SUFFIX}", group_thousands(count.0.get())));
    let latency = latency.map(|latency| format!("{} {MILLISECONDS_SUFFIX}", latency.as_millis()));
    match (count, latency) {
        (Some(count), Some(latency)) => Some(format!("{count}{STATS_SEPARATOR}{latency}")),
        (Some(single), None) | (None, Some(single)) => Some(single),
        (None, None) => None,
    }
}

fn render_hint(keys: &'static str, label: &'static str, palette: &Palette, scale: f32) -> El {
    row()
        .gap(KEY_GAP)
        .items_center()
        .child(
            text(keys)
                .motion(Spring::NONE)
                .font(gpui_text_style(FOOTER_SIZE, FOOTER_WEIGHT, scale))
                .color(palette.text.into()),
        )
        .child(
            text(label)
                .motion(Spring::NONE)
                .font(gpui_text_style(FOOTER_SIZE, FOOTER_WEIGHT, scale))
                .color(palette.muted_text.into()),
        )
}

pub(super) fn render(palette_state: &CommandPalette, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    let hints = row()
        .gap(FOOTER_GAP)
        .items_center()
        .children(HINTS.map(|(keys, label)| render_hint(keys, label, palette, scale)));
    let stats = stats_label(palette_state.track_count, palette_state.latency).map(|stats| {
        row().key(STATS_ID).child(
            text(stats)
                .motion(Spring::NONE)
                .font(gpui_text_style(FOOTER_SIZE, FOOTER_WEIGHT, scale))
                .color(palette.muted_text.into()),
        )
    });
    row()
        .key(FOOTER_ID)
        .w_full()
        .shrink_by(0.0)
        .items_center()
        .justify_between()
        .px(FOOTER_PADDING_X)
        .pt(FOOTER_PADDING_TOP)
        .border_layout()
        .border_sides([1.0, 0.0, 0.0, 0.0], palette.border.into())
        .child(hints)
        .children(stats)
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU64;
    use std::time::Duration;

    use loom_domain::TrackCount;

    use super::{group_thousands, stats_label};

    const LATENCY: Duration = Duration::from_millis(18);

    #[test]
    fn groups_thousands_with_commas() {
        assert_eq!(group_thousands(7), "7");
        assert_eq!(group_thousands(999), "999");
        assert_eq!(group_thousands(12_482), "12,482");
        assert_eq!(group_thousands(1_000_000), "1,000,000");
    }

    #[test]
    fn shows_the_library_size_and_the_search_time() {
        let count = NonZeroU64::new(12_482).map(TrackCount);

        assert_eq!(
            stats_label(count, Some(LATENCY)).as_deref(),
            Some("12,482 TRACKS · 18 MS")
        );
    }

    #[test]
    fn leaves_out_an_unknown_track_count() {
        assert_eq!(stats_label(None, Some(LATENCY)).as_deref(), Some("18 MS"));
        assert_eq!(stats_label(None, None), None);
    }
}
