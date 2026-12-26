use loom_ui_rune::{
    ACTION_MENU_CONTEXT, ADD_TO_QUEUE_KEYS, APP_SHELL_CONTEXT, CLOSE_PALETTE_KEYS,
    COMMAND_PALETTE_CONTEXT, CYCLE_REPEAT_KEYS, FOCUS_SEARCH_KEYS, MENU_ADD_TO_PLAYLIST_KEY,
    MENU_ADD_TO_QUEUE_KEY, MENU_BACK_KEYS, MENU_CONFIRM_KEYS, MENU_DOWN_KEYS, MENU_FAVORITE_KEY,
    MENU_GO_TO_ALBUM_KEY, MENU_GO_TO_ARTIST_KEY, MENU_LEFT_KEYS, MENU_PLAY_KEY, MENU_PLAY_NEXT_KEY,
    MENU_REMOVE_KEY, MENU_SHARE_KEY, MENU_START_MIX_KEY, MENU_UP_KEYS, MenuKey, NEXT_FILTER_KEYS,
    NEXT_RESULT_KEYS, NEXT_TRACK_KEYS, OPEN_SETTINGS_KEYS, PALETTE_INPUT_CONTEXT, PLAY_NEXT_KEYS,
    PLAYBACK_CONTEXT, PREVIOUS_FILTER_KEYS, PREVIOUS_RESULT_KEYS, PREVIOUS_TRACK_KEYS, QUIT_KEYS,
    REFRESH_LIBRARY_ALTERNATE_KEYS, REFRESH_LIBRARY_KEYS, SEEK_BACKWARD_KEYS, SEEK_FORWARD_KEYS,
    SHOW_ALBUMS_KEYS, SHOW_ARTISTS_KEYS, START_RADIO_KEYS, TOGGLE_MUTE_KEYS, TOGGLE_PLAYBACK_KEYS,
    TOGGLE_SHUFFLE_KEYS, VOLUME_DOWN_KEYS, VOLUME_UP_KEYS,
};

const GPUI_KEYMAP: &str = include_str!("../../loom-ui/src/keymap.rs");

fn extract_string_const(source: &'static str, name: &str) -> Option<&'static str> {
    let marker = format!("const {name}: &str = \"");
    let start = source.find(&marker)? + marker.len();
    let rest = &source[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn gpui_const_names(source: &'static str, suffix: &str) -> Vec<&'static str> {
    source
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            let rest = trimmed
                .strip_prefix("pub(crate) const ")
                .or_else(|| trimmed.strip_prefix("const "))?;
            let (name, _) = rest.split_once(": &str = \"")?;
            name.ends_with(suffix).then_some(name)
        })
        .collect()
}

fn gpui_menu_keys(source: &'static str) -> Vec<(&'static str, &'static str)> {
    let mut result = Vec::new();
    let mut current = None;
    for line in source.lines() {
        let trimmed = line.trim();
        let const_rest = trimmed
            .strip_prefix("pub(crate) const ")
            .or_else(|| trimmed.strip_prefix("const "));
        if let Some(rest) = const_rest
            && let Some(name) = rest.strip_suffix(": MenuKey = MenuKey {")
        {
            current = Some(name);
            continue;
        }
        if let Some(name) = current
            && let Some(rest) = trimmed.strip_prefix("keys: \"")
            && let Some(value) = rest.strip_suffix("\",")
        {
            result.push((name, value));
            current = None;
        }
    }
    result
}

fn translate_keys(keys: &str) -> String {
    keys.replace("secondary", "mod")
        .replace('-', "+")
        .replace(',', "comma")
}

fn ported_keys(name: &str) -> Option<&'static str> {
    Some(match name {
        "SHOW_ALBUMS_KEYS" => SHOW_ALBUMS_KEYS,
        "SHOW_ARTISTS_KEYS" => SHOW_ARTISTS_KEYS,
        "OPEN_SETTINGS_KEYS" => OPEN_SETTINGS_KEYS,
        "QUIT_KEYS" => QUIT_KEYS,
        "FOCUS_SEARCH_KEYS" => FOCUS_SEARCH_KEYS,
        "REFRESH_LIBRARY_KEYS" => REFRESH_LIBRARY_KEYS,
        "REFRESH_LIBRARY_ALTERNATE_KEYS" => REFRESH_LIBRARY_ALTERNATE_KEYS,
        "CLOSE_PALETTE_KEYS" => CLOSE_PALETTE_KEYS,
        "NEXT_FILTER_KEYS" => NEXT_FILTER_KEYS,
        "PREVIOUS_FILTER_KEYS" => PREVIOUS_FILTER_KEYS,
        "NEXT_RESULT_KEYS" => NEXT_RESULT_KEYS,
        "PREVIOUS_RESULT_KEYS" => PREVIOUS_RESULT_KEYS,
        "START_RADIO_KEYS" => START_RADIO_KEYS,
        "PLAY_NEXT_KEYS" => PLAY_NEXT_KEYS,
        "ADD_TO_QUEUE_KEYS" => ADD_TO_QUEUE_KEYS,
        "TOGGLE_PLAYBACK_KEYS" => TOGGLE_PLAYBACK_KEYS,
        "NEXT_TRACK_KEYS" => NEXT_TRACK_KEYS,
        "PREVIOUS_TRACK_KEYS" => PREVIOUS_TRACK_KEYS,
        "SEEK_FORWARD_KEYS" => SEEK_FORWARD_KEYS,
        "SEEK_BACKWARD_KEYS" => SEEK_BACKWARD_KEYS,
        "VOLUME_UP_KEYS" => VOLUME_UP_KEYS,
        "VOLUME_DOWN_KEYS" => VOLUME_DOWN_KEYS,
        "TOGGLE_MUTE_KEYS" => TOGGLE_MUTE_KEYS,
        "TOGGLE_SHUFFLE_KEYS" => TOGGLE_SHUFFLE_KEYS,
        "CYCLE_REPEAT_KEYS" => CYCLE_REPEAT_KEYS,
        "MENU_UP_KEYS" => MENU_UP_KEYS,
        "MENU_DOWN_KEYS" => MENU_DOWN_KEYS,
        "MENU_CONFIRM_KEYS" => MENU_CONFIRM_KEYS,
        "MENU_BACK_KEYS" => MENU_BACK_KEYS,
        "MENU_LEFT_KEYS" => MENU_LEFT_KEYS,
        _ => return None,
    })
}

fn ported_menu_key(name: &str) -> Option<MenuKey> {
    Some(match name {
        "MENU_PLAY_KEY" => MENU_PLAY_KEY,
        "MENU_PLAY_NEXT_KEY" => MENU_PLAY_NEXT_KEY,
        "MENU_ADD_TO_QUEUE_KEY" => MENU_ADD_TO_QUEUE_KEY,
        "MENU_ADD_TO_PLAYLIST_KEY" => MENU_ADD_TO_PLAYLIST_KEY,
        "MENU_FAVORITE_KEY" => MENU_FAVORITE_KEY,
        "MENU_GO_TO_ALBUM_KEY" => MENU_GO_TO_ALBUM_KEY,
        "MENU_GO_TO_ARTIST_KEY" => MENU_GO_TO_ARTIST_KEY,
        "MENU_START_MIX_KEY" => MENU_START_MIX_KEY,
        "MENU_SHARE_KEY" => MENU_SHARE_KEY,
        "MENU_REMOVE_KEY" => MENU_REMOVE_KEY,
        _ => return None,
    })
}

fn ported_context(name: &str) -> Option<&'static str> {
    Some(match name {
        "APP_SHELL_CONTEXT" => APP_SHELL_CONTEXT,
        "COMMAND_PALETTE_CONTEXT" => COMMAND_PALETTE_CONTEXT,
        "PALETTE_INPUT_CONTEXT" => PALETTE_INPUT_CONTEXT,
        "ACTION_MENU_CONTEXT" => ACTION_MENU_CONTEXT,
        "PLAYBACK_CONTEXT" => PLAYBACK_CONTEXT,
        _ => return None,
    })
}

#[test]
fn key_constants_match_the_gpui_keymap() {
    let names = gpui_const_names(GPUI_KEYMAP, "_KEYS");
    assert_eq!(names.len(), 30);
    for name in names {
        let gpui_value = extract_string_const(GPUI_KEYMAP, name);
        let expected = gpui_value.map(translate_keys);
        assert!(gpui_value.is_some(), "could not read GPUI constant {name}");
        assert_eq!(
            ported_keys(name),
            expected.as_deref(),
            "key constant {name}"
        );
    }
}

#[test]
fn menu_keys_match_the_gpui_keymap() {
    let entries = gpui_menu_keys(GPUI_KEYMAP);
    assert_eq!(entries.len(), 10);
    for (name, gpui_value) in entries {
        let expected = translate_keys(gpui_value);
        let actual = ported_menu_key(name).map(|key| key.keys);
        assert_eq!(actual, Some(expected.as_str()), "menu key {name}");
    }
}

#[test]
fn contexts_match_the_gpui_keymap() {
    let names = gpui_const_names(GPUI_KEYMAP, "_CONTEXT");
    assert_eq!(names.len(), 5);
    for name in names {
        let gpui_value = extract_string_const(GPUI_KEYMAP, name);
        let expected = gpui_value.map(|value| value.replace(" > ", " && "));
        assert!(gpui_value.is_some(), "could not read GPUI constant {name}");
        assert_eq!(
            ported_context(name),
            expected.as_deref(),
            "context constant {name}"
        );
    }
}
