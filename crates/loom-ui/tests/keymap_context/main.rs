use loom_ui::{
    ACTION_MENU_CONTEXT, APP_SHELL_CONTEXT, COMMAND_PALETTE_CONTEXT, CloseCommandPalette,
    CloseNowPlaying, CycleRepeat, MenuAddToPlaylist, MenuAddToQueue, MenuBack, MenuConfirm,
    MenuDown, MenuFavorite, MenuGoToAlbum, MenuGoToArtist, MenuPlay, MenuPlayNext, MenuRemove,
    MenuShare, MenuStartMix, MenuUp, NextPaletteFilter, NextTrack, OpenCommandPalette,
    OpenSettings, PaletteAddToQueue, PalettePlayNext, PaletteStartRadio, PreviousPaletteFilter,
    PreviousTrack, Quit, RefreshLibrary, SeekBackward, SeekForward, SelectNextResult,
    SelectPreviousResult, ShowAlbums, ShowArtists, ToggleMute, TogglePlayback, ToggleShuffle,
    ToggleSidebar, VolumeDown, VolumeUp, keymap,
};
use rune::{Action, Cx, El, Env, Key, KeyEvent, KeyPlatform, Mods, Runtime, TextEdit, col, el};

mod expected;

use expected::{Place, expected_action, unique_keys};

const WINDOW_SIZE: (f32, f32) = (400.0, 300.0);
const FIELD_STYLE: (f32, f32) = (14.0, 400.0);
const FOCUSABLE_SIZE: (f32, f32) = (120.0, 20.0);
const FIELD_SIZE: (f32, f32) = (200.0, 24.0);

const ACTION_IDS: [&str; 40] = [
    ShowAlbums::ID,
    ShowArtists::ID,
    ToggleSidebar::ID,
    OpenSettings::ID,
    OpenCommandPalette::ID,
    CloseCommandPalette::ID,
    NextPaletteFilter::ID,
    PreviousPaletteFilter::ID,
    SelectNextResult::ID,
    SelectPreviousResult::ID,
    PaletteStartRadio::ID,
    PalettePlayNext::ID,
    PaletteAddToQueue::ID,
    RefreshLibrary::ID,
    Quit::ID,
    MenuUp::ID,
    MenuDown::ID,
    MenuConfirm::ID,
    MenuBack::ID,
    MenuPlay::ID,
    MenuPlayNext::ID,
    MenuAddToQueue::ID,
    MenuAddToPlaylist::ID,
    MenuFavorite::ID,
    MenuGoToAlbum::ID,
    MenuGoToArtist::ID,
    MenuStartMix::ID,
    MenuShare::ID,
    MenuRemove::ID,
    TogglePlayback::ID,
    NextTrack::ID,
    PreviousTrack::ID,
    SeekForward::ID,
    SeekBackward::ID,
    VolumeUp::ID,
    VolumeDown::ID,
    ToggleMute::ID,
    ToggleShuffle::ID,
    CycleRepeat::ID,
    CloseNowPlaying::ID,
];

#[derive(Default)]
struct MatrixState {
    recorded: Vec<&'static str>,
    shell_edit: TextEdit,
    palette_edit: TextEdit,
}

fn field_style() -> rune::TextStyle {
    rune::TextStyle::new(FIELD_STYLE.0, FIELD_STYLE.1)
}

fn focusable(key: &str) -> El {
    el().key(key)
        .size(FOCUSABLE_SIZE.0, FOCUSABLE_SIZE.1)
        .focusable(true)
}

fn matrix_view(state: &MatrixState, _: &mut Cx<MatrixState>) -> El {
    let shell = col()
        .key("shell")
        .key_context(APP_SHELL_CONTEXT)
        .size(WINDOW_SIZE.0, WINDOW_SIZE.1)
        .child(focusable("shell-focus"))
        .child(
            loom_ui::text_field(
                &state.shell_edit,
                field_style(),
                "Shell field",
                |s: &mut MatrixState| &mut s.shell_edit,
            )
            .key("shell-field")
            .size(FIELD_SIZE.0, FIELD_SIZE.1),
        )
        .child(
            col()
                .key("palette")
                .key_context(COMMAND_PALETTE_CONTEXT)
                .child(focusable("palette-focus"))
                .child(
                    loom_ui::text_field(
                        &state.palette_edit,
                        field_style(),
                        "Palette field",
                        |s: &mut MatrixState| &mut s.palette_edit,
                    )
                    .key("palette-field")
                    .size(FIELD_SIZE.0, FIELD_SIZE.1),
                ),
        )
        .child(
            col()
                .key("menu")
                .key_context(ACTION_MENU_CONTEXT)
                .child(focusable("menu-focus")),
        );
    let mut root = col()
        .key("root")
        .child(focusable("outside-focus"))
        .child(shell);
    for id in ACTION_IDS {
        root = root.on_action_id(id, move |state: &mut MatrixState, _| {
            state.recorded.push(id);
            true
        });
    }
    root
}

fn mods(platform: KeyPlatform, primary: bool, shift: bool) -> Mods {
    if !primary {
        return Mods {
            shift,
            ..Mods::default()
        };
    }
    if platform == KeyPlatform::Mac {
        Mods {
            cmd: true,
            shift,
            ..Mods::default()
        }
    } else {
        Mods {
            ctrl: true,
            shift,
            ..Mods::default()
        }
    }
}

fn command_or_text(character: char, primary: bool) -> Key {
    if primary {
        Key::Command(character)
    } else {
        Key::Text(character.to_string())
    }
}

fn key_from_token(token: &str, primary: bool) -> Key {
    match token {
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "escape" => Key::Escape,
        "enter" => Key::Enter,
        "tab" => Key::Tab,
        "backspace" => Key::Backspace,
        "space" => Key::Text(" ".to_owned()),
        "comma" => command_or_text(',', primary),
        "f5" => Key::Function(5),
        other => {
            let mut characters = other.chars();
            match (characters.next(), characters.next()) {
                (Some(character), None) => command_or_text(character, primary),
                _ => Key::Text(other.to_owned()),
            }
        }
    }
}

fn key_event(keys: &str, platform: KeyPlatform) -> KeyEvent {
    let mut primary = false;
    let mut shift = false;
    let mut token = "";
    let mut parts = keys.split('+').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_some() {
            match part {
                "mod" => primary = true,
                "shift" => shift = true,
                _ => {}
            }
        } else {
            token = part;
        }
    }
    KeyEvent {
        key: key_from_token(token, primary),
        mods: mods(platform, primary, shift),
    }
}

#[test]
fn the_keymap_has_every_loom_binding() {
    assert_eq!(keymap().bindings().len(), 42);
}

#[test]
fn each_action_applies_only_in_its_context() {
    for platform in [KeyPlatform::Mac, KeyPlatform::Linux] {
        let mut runtime = Runtime::new(
            MatrixState::default(),
            matrix_view,
            WINDOW_SIZE,
            Env::default(),
        )
        .with_keymap(keymap());
        runtime.set_key_platform(platform);
        runtime.frame(0.0);

        for key in unique_keys() {
            let event = key_event(key, platform);
            for place in Place::ALL {
                runtime.update(|_, tx| tx.focus(place.focus_key(), false));
                runtime.frame(0.0);
                runtime.state.recorded.clear();
                runtime.key(event.clone());
                runtime.frame(0.0);

                let expected = expected_action(key, place);
                let recorded = runtime.state.recorded.as_slice();
                match expected {
                    Some(action) => assert_eq!(
                        recorded,
                        [action].as_slice(),
                        "platform {platform:?}, key {key} at {place:?}"
                    ),
                    None => assert!(
                        recorded.is_empty(),
                        "platform {platform:?}, key {key} at {place:?} fired {recorded:?}"
                    ),
                }
            }
        }
    }
}
