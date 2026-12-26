use std::time::Duration;

use loom_audio::Command;
use loom_domain::{PlaybackEvent, PlaybackState, RepeatMode, Volume};
use rune::{Key, Mods};

use super::{deliver, press, started};
use crate::fixtures::FakeLibrary;
use crate::shell::album_page::FILTER_ID;
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[test]
fn playback_shortcuts_reach_the_engine_and_mute_restores_the_volume() -> TestResult {
    let (mut runtime, executor, connector) = started();
    let primary_shift = Mods {
        shift: true,
        ..Mods::CMD
    };
    let quieter = Volume::try_from(95)?;
    let louder = Volume::FULL;
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::Progress {
            position: Duration::from_secs(20),
        }],
    );
    for (key, mods, command) in [
        (Key::Text(" ".into()), Mods::NONE, Command::Pause),
        (Key::Right, Mods::CMD, Command::Next),
        (Key::Left, Mods::CMD, Command::Previous),
        (
            Key::Right,
            Mods::SHIFT,
            Command::Seek(Duration::from_secs(25)),
        ),
    ] {
        press(&mut runtime, key, mods);
        assert_eq!(connector.player.commands().last(), Some(&command));
    }
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::Progress {
            position: Duration::from_secs(20),
        }],
    );
    press(&mut runtime, Key::Left, Mods::SHIFT);
    assert_eq!(
        connector.player.commands().last(),
        Some(&Command::Seek(Duration::from_secs(15)))
    );
    for (key, mods, command) in [
        (Key::Down, Mods::CMD, Command::SetVolume(quieter)),
        (Key::Up, Mods::CMD, Command::SetVolume(louder)),
        (Key::Down, Mods::CMD, Command::SetVolume(quieter)),
        (
            Key::Text("m".into()),
            primary_shift,
            Command::SetVolume(Volume::MUTED),
        ),
        (
            Key::Text("m".into()),
            primary_shift,
            Command::SetVolume(quieter),
        ),
        (
            Key::Text("r".into()),
            primary_shift,
            Command::SetRepeat(RepeatMode::All),
        ),
    ] {
        press(&mut runtime, key, mods);
        assert_eq!(connector.player.commands().last(), Some(&command));
    }
    press(&mut runtime, Key::Text("s".into()), Mods::CMD);
    assert!(matches!(
        connector.player.commands().last(),
        Some(Command::EnableShuffle(_))
    ));
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StateChanged(PlaybackState::Paused)],
    );
    press(&mut runtime, Key::Text(" ".into()), Mods::NONE);
    assert_eq!(connector.player.commands().last(), Some(&Command::Resume));
    Ok(())
}

#[test]
fn playback_shortcuts_are_ignored_while_a_text_field_is_focused() {
    let Some((mut runtime, executor, connector)) = open_library(
        FakeLibrary::default(),
        crate::shell::test_support::albums_settings(),
    ) else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, "album-0");
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    click(&mut runtime, FILTER_ID);
    let before = connector.player.commands().len();
    press(&mut runtime, Key::Text(" ".into()), Mods::NONE);
    press(&mut runtime, Key::Down, Mods::CMD);
    press(
        &mut runtime,
        Key::Text("m".into()),
        Mods {
            shift: true,
            ..Mods::CMD
        },
    );
    assert_eq!(
        connector.player.commands().len(),
        before,
        "the focused text field keeps playback shortcuts"
    );
    let filter = require_fixture(
        runtime
            .state
            .browser()
            .and_then(|browser| browser.album.as_ref())
            .and_then(|page| page.ready_filter())
            .map(|filter| filter.text.clone()),
    );
    assert!(
        filter.starts_with(' '),
        "the space reached the field: {filter:?}"
    );
}
