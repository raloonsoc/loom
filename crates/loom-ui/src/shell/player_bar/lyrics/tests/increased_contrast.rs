use loom_domain::{ContrastPreference, Theme};
use rune::{Color, ElementInfo};

use super::super::ink::CURRENT_MARK_KEY;
use super::*;
use crate::{Appearance, ContrastLevel, contrast};

const READABLE: f32 = 7.0;
const TOLERANCE: f32 = 0.001;

fn settings(theme: Theme) -> Settings {
    Settings {
        theme,
        contrast: ContrastPreference::Increased,
        ..Settings::default()
    }
}

fn palette(theme: Theme) -> Palette {
    let settings = settings(theme);
    ActiveTheme::new(
        Appearance::resolve(theme, false),
        settings.window_material,
        settings.accent,
        ContrastLevel::Increased,
    )
    .palette
}

fn text_element(runtime: &Runtime<Shell>, label: &str) -> ElementInfo {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(label))
        .unwrap_or_else(|| unreachable!("{label} is on screen"))
}

fn assert_solid(runtime: &Runtime<Shell>, label: &str, color: Color) {
    let element = text_element(runtime, label);

    assert_eq!(element.text_color, Some(color), "{label}");
    assert!((element.opacity - 1.0).abs() < TOLERANCE, "{label} fades");
    assert!(
        (element.layer_opacity - 1.0).abs() < TOLERANCE,
        "{label} is in a faded layer"
    );
}

fn marked_lines(runtime: &Runtime<Shell>) -> Vec<String> {
    runtime
        .elements()
        .into_iter()
        .filter(|element| element.key.as_deref() == Some(CURRENT_MARK_KEY))
        .map(|element| element.path)
        .collect()
}

#[test]
fn every_line_is_readable_and_the_current_one_stands_out() {
    for theme in [Theme::Light, Theme::Dark] {
        let palette = palette(theme);
        for color in [palette.text, palette.muted_text] {
            assert!(contrast(color, palette.sheet_panel) >= READABLE);
            assert!(contrast(color, palette.hover_background) >= READABLE);
        }
        let (mut runtime, executor, connector) = lyrics_open_with(Some(synced()), settings(theme));

        progress(&mut runtime, &executor, &connector, 13_000);
        run_for(&mut runtime, SETTLE_TIME);

        assert_eq!(highlighted(&runtime), Some(1));
        assert_solid(&runtime, "Line 0", palette.muted_text.into());
        assert_solid(&runtime, "Line 1", palette.text.into());
        assert_solid(&runtime, "Line 2", palette.muted_text.into());
    }
}

#[test]
fn only_the_current_line_has_a_mark_beside_it() {
    let (mut runtime, executor, connector) =
        lyrics_open_with(Some(synced()), settings(Theme::Light));
    progress(&mut runtime, &executor, &connector, 13_000);
    run_for(&mut runtime, SETTLE_TIME);

    let marked = marked_lines(&runtime);
    assert_eq!(marked.len(), 1, "{marked:?}");
    assert!(marked[0].contains(&lyrics_line(1)), "{marked:?}");
    let mark = runtime.presented(CURRENT_MARK_KEY).map(|(rect, _)| rect);
    let text = text_element(&runtime, "Line 1").rect;
    assert!(
        mark.is_some_and(|[left, _, width, height]| {
            width > 0.0 && height > 0.0 && left + width < text[0]
        }),
        "{mark:?} is beside {text:?}"
    );

    progress(&mut runtime, &executor, &connector, 31_000);
    run_for(&mut runtime, SETTLE_TIME);

    let marked = marked_lines(&runtime);
    assert_eq!(marked.len(), 1, "{marked:?}");
    assert!(marked[0].contains(&lyrics_line(2)), "{marked:?}");
}

#[test]
fn a_word_timed_line_and_the_next_one_do_not_fade() {
    let (mut runtime, executor, connector) =
        lyrics_open_with(Some(word_timed()), settings(Theme::Dark));
    progress(&mut runtime, &executor, &connector, WORD_LINE_START + 1_500);
    run_for(&mut runtime, SETTLE_TIME);

    let palette = palette(Theme::Dark);
    assert_solid(&runtime, "Both sides", palette.text.into());
    assert_solid(&runtime, "Then never", palette.muted_text.into());
}

#[test]
fn plain_lyrics_use_the_main_text_colour() {
    let (runtime, _, _) = lyrics_open_with(
        Some(Lyrics::Plain(PLAIN_TEXT.to_owned())),
        settings(Theme::Light),
    );

    assert_solid(&runtime, "First verse", palette(Theme::Light).text.into());
}

#[test]
fn scrolled_lyrics_do_not_fade_at_the_edges() {
    let (mut runtime, _, _) = lyrics_open_with(Some(long_synced()), settings(Theme::Light));
    run_for(&mut runtime, SETTLE_TIME);

    runtime.update(|_, tx| tx.scroll_to_instant(LINES_KEY, 0.0, MID_SCROLL));
    runtime.frame(0.0);

    assert_eq!(edge_fades(&runtime), [0.0; 4]);
}

#[test]
fn standard_contrast_has_no_mark() {
    let (mut runtime, executor, connector) = lyrics_open(Some(synced()));
    progress(&mut runtime, &executor, &connector, 13_000);

    assert_eq!(marked_lines(&runtime), Vec::<String>::new());
}
