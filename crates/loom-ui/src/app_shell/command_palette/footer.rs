use std::time::Duration;

use gpui_kit::{
    AnyElement, App, Context, InteractiveElement, IntoElement, ParentElement, Styled,
    TestSupportExt, div, px,
};
use loom_domain::TrackCount;

use super::CommandPalette;
use crate::theme::palette;

pub(in crate::app_shell) const STATS_ID: &str = "palette-stats";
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

fn render_hint(keys: &'static str, label: &'static str, cx: &App) -> AnyElement {
    div()
        .flex()
        .gap(px(KEY_GAP))
        .child(div().text_color(palette(cx).text).child(keys))
        .child(label)
        .into_any_element()
}

impl CommandPalette {
    pub(super) fn render_footer(&self, cx: &mut Context<Self>) -> AnyElement {
        let stats = stats_label(self.track_count, self.latency)
            .map(|stats| div().id(STATS_ID).test_support().child(stats));
        div()
            .flex()
            .justify_between()
            .px(px(FOOTER_PADDING_X))
            .pt(px(FOOTER_PADDING_TOP))
            .border_t_1()
            .border_color(palette(cx).border)
            .text_size(px(FOOTER_SIZE))
            .text_color(palette(cx).muted_text)
            .child(
                div()
                    .flex()
                    .gap(px(FOOTER_GAP))
                    .children(HINTS.map(|(keys, label)| render_hint(keys, label, cx))),
            )
            .children(stats)
            .into_any_element()
    }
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
