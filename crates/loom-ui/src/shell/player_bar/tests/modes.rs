use rune::a11y::Toggled;
use rune::{Color, Runtime};

use super::super::view::{
    REPEAT_DOT_KEY, REPEAT_KEY, REPEAT_ONE_MARK_KEY, SHUFFLE_DOT_KEY, SHUFFLE_KEY,
};
use super::started;
use crate::shell::Shell;
use crate::shell::test_support::click;

fn rect(runtime: &Runtime<Shell>, key: &str) -> [f32; 4] {
    let Some((rect, _)) = runtime.presented(key) else {
        unreachable!("{key} is drawn");
    };
    rect
}

fn icon_of(runtime: &Runtime<Shell>, button: &str) -> ([f32; 4], Option<Color>) {
    let elements = runtime.elements();
    let Some(start) = elements
        .iter()
        .position(|element| element.key.as_deref() == Some(button))
    else {
        unreachable!("{button} is drawn");
    };
    let icon = elements.iter().skip(start + 1).find(|element| {
        element.key.is_none() && element.text.is_none() && element.text_color.is_some()
    });
    let Some(icon) = icon else {
        unreachable!("{button} has an icon");
    };
    (icon.rect, icon.text_color)
}

fn toggled(runtime: &mut Runtime<Shell>, label: &str) -> Option<Toggled> {
    runtime
        .accessibility_tree()
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some(label))
        .and_then(|(_, node)| node.toggled())
}

#[test]
fn a_mode_that_is_on_takes_the_accent_and_a_dot_without_moving() {
    for (button, dot) in [(SHUFFLE_KEY, SHUFFLE_DOT_KEY), (REPEAT_KEY, REPEAT_DOT_KEY)] {
        let (mut runtime, _, _) = started();
        let off_button = rect(&runtime, button);
        let off_icon = icon_of(&runtime, button);
        assert!(runtime.find(dot).is_none(), "{button} is off");

        click(&mut runtime, button);

        let on_icon = icon_of(&runtime, button);
        assert_eq!(rect(&runtime, button), off_button);
        assert_eq!(on_icon.0, off_icon.0);
        assert_ne!(on_icon.1, off_icon.1);
        let accent: Color = runtime
            .state
            .active_theme(true, crate::ContrastLevel::Standard)
            .palette
            .playing_accent
            .into();
        assert_eq!(on_icon.1, Some(accent));
        let [_, dot_y, _, _] = rect(&runtime, dot);
        assert!(dot_y >= on_icon.0[1] + on_icon.0[3], "the dot sits below");
    }
}

#[test]
fn repeating_one_song_is_marked_apart_from_repeating_all() {
    let (mut runtime, _, _) = started();
    assert!(runtime.find(REPEAT_ONE_MARK_KEY).is_none());
    click(&mut runtime, REPEAT_KEY);
    assert!(runtime.find(REPEAT_ONE_MARK_KEY).is_none(), "repeat all");
    click(&mut runtime, REPEAT_KEY);
    assert!(
        runtime.presented(REPEAT_ONE_MARK_KEY).is_some(),
        "repeat one"
    );
    assert!(runtime.presented(REPEAT_DOT_KEY).is_some());
    click(&mut runtime, REPEAT_KEY);
    assert!(runtime.find(REPEAT_ONE_MARK_KEY).is_none(), "off");
}

#[test]
fn shuffle_and_repeat_tell_assistive_technology_whether_they_are_on() {
    let (mut runtime, _, _) = started();
    assert_eq!(
        toggled(&mut runtime, "Turn on shuffle"),
        Some(Toggled::False)
    );
    assert_eq!(toggled(&mut runtime, "Repeat all"), Some(Toggled::False));
    click(&mut runtime, SHUFFLE_KEY);
    click(&mut runtime, REPEAT_KEY);
    assert_eq!(
        toggled(&mut runtime, "Turn off shuffle"),
        Some(Toggled::True)
    );
    assert_eq!(toggled(&mut runtime, "Repeat one"), Some(Toggled::True));
}
