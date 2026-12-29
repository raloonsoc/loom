use rune::{Env, Runtime};

use super::view::QUIT_BUTTON_ID;
use super::{StartupFailure, StartupFailureWindow, WINDOW_SIZE, startup_failure_app};
use crate::theme::contrast_samples::{aquatic, belongs, desert};

const FAILURES: [StartupFailure; 4] = [
    StartupFailure::NewerData,
    StartupFailure::DataUnavailable,
    StartupFailure::ConfigFolderUnavailable,
    StartupFailure::InvalidLogFilter,
];
const RELEASES: &str = "github.com/raloonsoc/loom/releases";

fn open(failure: StartupFailure) -> Runtime<StartupFailureWindow> {
    let mut runtime = startup_failure_app(failure).headless_runtime(WINDOW_SIZE, Env::default());
    runtime.frame(0.0);
    runtime
}

fn has_text(runtime: &Runtime<StartupFailureWindow>, expected: &str) -> bool {
    runtime
        .elements()
        .into_iter()
        .any(|element| element.text.as_deref() == Some(expected))
}

#[test]
fn every_failure_says_what_happened_and_what_to_do() {
    for failure in FAILURES {
        let runtime = open(failure);

        assert!(has_text(&runtime, failure.title()), "{failure:?}");
        assert!(has_text(&runtime, failure.cause()), "{failure:?}");
        assert!(has_text(&runtime, failure.remedy()), "{failure:?}");
    }
}

#[test]
fn newer_data_asks_for_an_update_and_says_where_to_get_it() {
    assert_eq!(StartupFailure::NewerData.title(), "Loom needs an update");
    assert!(StartupFailure::NewerData.remedy().contains(RELEASES));
}

#[test]
fn no_message_suggests_deleting_the_data() {
    for failure in FAILURES {
        let message = format!("{} {}", failure.cause(), failure.remedy()).to_lowercase();

        for word in ["delete", "erase", "reset"] {
            assert!(!message.contains(word), "{failure:?} says {word}");
        }
    }
}

#[test]
fn quit_closes_loom() {
    let mut runtime = open(StartupFailure::NewerData);

    assert!(runtime.take_shell_request().is_none());
    assert!(runtime.try_click(QUIT_BUTTON_ID).is_ok());
    runtime.frame(0.0);

    assert!(runtime.take_shell_request().is_some());
}

#[test]
fn the_message_uses_the_colours_of_the_contrast_theme() {
    for theme in [aquatic(), desert()] {
        let mut runtime = open(StartupFailure::NewerData);
        runtime.set_system_contrast(Some(theme));
        runtime.frame(0.0);

        for element in runtime.elements() {
            let painted = [Some(element.fill), element.border_color, element.text_color];
            for color in painted.into_iter().flatten() {
                assert!(
                    color.a <= f32::EPSILON || belongs(color, &theme),
                    "{} paints {color:?}",
                    element.path
                );
            }
        }
    }
}
