pub const SHOW_ALBUMS_KEYS: &str = "mod+1";
pub const SHOW_ARTISTS_KEYS: &str = "mod+2";
pub const OPEN_SETTINGS_KEYS: &str = "mod+comma";
pub const QUIT_KEYS: &str = "mod+q";
pub const TOGGLE_SIDEBAR_KEYS: &str = "mod+b";
pub const FOCUS_SEARCH_KEYS: &str = "mod+k";
pub const REFRESH_LIBRARY_KEYS: &str = "f5";
pub const REFRESH_LIBRARY_ALTERNATE_KEYS: &str = "mod+r";
pub const CLOSE_PALETTE_KEYS: &str = "escape";
pub const CLOSE_NOW_PLAYING_KEYS: &str = "escape";
pub const NEXT_FILTER_KEYS: &str = "tab";
pub const PREVIOUS_FILTER_KEYS: &str = "shift+tab";
pub const NEXT_RESULT_KEYS: &str = "down";
pub const PREVIOUS_RESULT_KEYS: &str = "up";
pub const START_RADIO_KEYS: &str = "mod+r";
pub const PLAY_NEXT_KEYS: &str = "mod+shift+n";
pub const ADD_TO_QUEUE_KEYS: &str = "mod+shift+a";
pub const TOGGLE_PLAYBACK_KEYS: &str = "space";
pub const NEXT_TRACK_KEYS: &str = "mod+right";
pub const PREVIOUS_TRACK_KEYS: &str = "mod+left";
pub const SEEK_FORWARD_KEYS: &str = "shift+right";
pub const SEEK_BACKWARD_KEYS: &str = "shift+left";
pub const VOLUME_UP_KEYS: &str = "mod+up";
pub const VOLUME_DOWN_KEYS: &str = "mod+down";
pub const TOGGLE_MUTE_KEYS: &str = "mod+shift+m";
pub const TOGGLE_SHUFFLE_KEYS: &str = "mod+s";
pub const CYCLE_REPEAT_KEYS: &str = "mod+shift+r";
pub const MENU_UP_KEYS: &str = "up";
pub const MENU_DOWN_KEYS: &str = "down";
pub const MENU_CONFIRM_KEYS: &str = "enter";
pub const MENU_BACK_KEYS: &str = "escape";
pub const MENU_LEFT_KEYS: &str = "left";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuKey {
    pub keys: &'static str,
    pub cap: &'static str,
}

pub const MENU_PLAY_KEY: MenuKey = MenuKey {
    keys: "p",
    cap: "P",
};
pub const MENU_PLAY_NEXT_KEY: MenuKey = MenuKey {
    keys: "n",
    cap: "N",
};
pub const MENU_ADD_TO_QUEUE_KEY: MenuKey = MenuKey {
    keys: "q",
    cap: "Q",
};
pub const MENU_ADD_TO_PLAYLIST_KEY: MenuKey = MenuKey {
    keys: "a",
    cap: "A",
};
pub const MENU_FAVORITE_KEY: MenuKey = MenuKey {
    keys: "l",
    cap: "L",
};
pub const MENU_GO_TO_ALBUM_KEY: MenuKey = MenuKey {
    keys: "g",
    cap: "G",
};
pub const MENU_GO_TO_ARTIST_KEY: MenuKey = MenuKey {
    keys: "r",
    cap: "R",
};
pub const MENU_START_MIX_KEY: MenuKey = MenuKey {
    keys: "m",
    cap: "M",
};
pub const MENU_SHARE_KEY: MenuKey = MenuKey {
    keys: "s",
    cap: "S",
};
pub const MENU_CHOOSE_PHOTO_KEY: MenuKey = MenuKey {
    keys: "c",
    cap: "C",
};
pub const MENU_REMOVE_PHOTO_KEY: MenuKey = MenuKey {
    keys: "r",
    cap: "R",
};
pub const MENU_REMOVE_KEY: MenuKey = MenuKey {
    keys: "backspace",
    cap: "⌫",
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub label: &'static str,
    pub keys: &'static str,
}

pub const SHORTCUTS: [Shortcut; 7] = [
    Shortcut {
        label: "Search music",
        keys: FOCUS_SEARCH_KEYS,
    },
    Shortcut {
        label: "Show albums",
        keys: SHOW_ALBUMS_KEYS,
    },
    Shortcut {
        label: "Show artists",
        keys: SHOW_ARTISTS_KEYS,
    },
    Shortcut {
        label: "Collapse or expand the sidebar",
        keys: TOGGLE_SIDEBAR_KEYS,
    },
    Shortcut {
        label: "Refresh library",
        keys: REFRESH_LIBRARY_KEYS,
    },
    Shortcut {
        label: "Open settings",
        keys: OPEN_SETTINGS_KEYS,
    },
    Shortcut {
        label: "Close now playing",
        keys: CLOSE_NOW_PLAYING_KEYS,
    },
];

pub const PLAYBACK_SHORTCUTS: [Shortcut; 10] = [
    Shortcut {
        label: "Play or pause",
        keys: TOGGLE_PLAYBACK_KEYS,
    },
    Shortcut {
        label: "Next track",
        keys: NEXT_TRACK_KEYS,
    },
    Shortcut {
        label: "Previous track",
        keys: PREVIOUS_TRACK_KEYS,
    },
    Shortcut {
        label: "Seek forward",
        keys: SEEK_FORWARD_KEYS,
    },
    Shortcut {
        label: "Seek backward",
        keys: SEEK_BACKWARD_KEYS,
    },
    Shortcut {
        label: "Volume up",
        keys: VOLUME_UP_KEYS,
    },
    Shortcut {
        label: "Volume down",
        keys: VOLUME_DOWN_KEYS,
    },
    Shortcut {
        label: "Mute",
        keys: TOGGLE_MUTE_KEYS,
    },
    Shortcut {
        label: "Shuffle",
        keys: TOGGLE_SHUFFLE_KEYS,
    },
    Shortcut {
        label: "Repeat",
        keys: CYCLE_REPEAT_KEYS,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShortcutPlatform {
    Mac,
    Other,
}

fn current_shortcut_platform() -> ShortcutPlatform {
    if cfg!(target_os = "macos") {
        ShortcutPlatform::Mac
    } else {
        ShortcutPlatform::Other
    }
}

const CTRL_MODIFIER: u8 = 1 << 0;
const ALT_MODIFIER: u8 = 1 << 1;
const SHIFT_MODIFIER: u8 = 1 << 2;
const PRIMARY_MODIFIER: u8 = 1 << 3;
const WIN_MODIFIER: u8 = 1 << 4;
const MAX_FUNCTION_KEY: u8 = 24;
const MAX_LABEL_PARTS: usize = 6;

fn key_label(key: &str, platform: ShortcutPlatform) -> String {
    let mac = platform == ShortcutPlatform::Mac;
    match key {
        "comma" => ",".to_owned(),
        "space" => "Space".to_owned(),
        "backspace" => if mac { "⌫" } else { "Backspace" }.to_owned(),
        "delete" => if mac { "⌫" } else { "Delete" }.to_owned(),
        "escape" => if mac { "⎋" } else { "Esc" }.to_owned(),
        "enter" => if mac { "⏎" } else { "Enter" }.to_owned(),
        "left" => if mac { "←" } else { "Left" }.to_owned(),
        "right" => if mac { "→" } else { "Right" }.to_owned(),
        "up" => if mac { "↑" } else { "Up" }.to_owned(),
        "down" => if mac { "↓" } else { "Down" }.to_owned(),
        _ => function_key_label(key).unwrap_or_else(|| generic_key_label(key)),
    }
}

fn function_key_label(key: &str) -> Option<String> {
    let number = key
        .strip_prefix('f')?
        .parse::<u8>()
        .ok()
        .filter(|number| (1..=MAX_FUNCTION_KEY).contains(number))?;
    Some(format!("F{number}"))
}

fn generic_key_label(key: &str) -> String {
    if key.len() == 1 {
        return key.to_ascii_uppercase();
    }
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(first), Some(second)) => {
            let mut label = String::with_capacity(key.len());
            label.push(first.to_ascii_uppercase());
            label.push(second);
            label.extend(chars);
            label
        }
        _ => key.to_owned(),
    }
}

fn shortcut_label_on(keys: &str, platform: ShortcutPlatform) -> String {
    let separator = if platform == ShortcutPlatform::Mac {
        ""
    } else {
        "+"
    };
    shortcut_keycaps_on(keys, platform).join(separator)
}

fn shortcut_keycaps_on(keys: &str, platform: ShortcutPlatform) -> Vec<String> {
    let mut source = keys.split('+').peekable();
    let mut modifiers = 0u8;
    let mut key = None;
    while let Some(part) = source.next() {
        if source.peek().is_some() {
            match part {
                "ctrl" => modifiers |= CTRL_MODIFIER,
                "alt" => modifiers |= ALT_MODIFIER,
                "shift" => modifiers |= SHIFT_MODIFIER,
                "mod" => modifiers |= PRIMARY_MODIFIER,
                "cmd" | "win" => modifiers |= WIN_MODIFIER,
                _ => return vec![keys.to_owned()],
            }
        } else {
            key = Some(part);
        }
    }
    let Some(key) = key else {
        return vec![keys.to_owned()];
    };
    let mac = platform == ShortcutPlatform::Mac;
    let key = key_label(key, platform);
    let mut rendered: Vec<&str> = Vec::with_capacity(MAX_LABEL_PARTS);
    if mac {
        if modifiers & CTRL_MODIFIER != 0 {
            rendered.push("⌃");
        }
        if modifiers & ALT_MODIFIER != 0 {
            rendered.push("⌥");
        }
        if modifiers & SHIFT_MODIFIER != 0 {
            rendered.push("⇧");
        }
        if modifiers & (PRIMARY_MODIFIER | WIN_MODIFIER) != 0 {
            rendered.push("⌘");
        }
    } else {
        if modifiers & (CTRL_MODIFIER | PRIMARY_MODIFIER) != 0 {
            rendered.push("Ctrl");
        }
        if modifiers & ALT_MODIFIER != 0 {
            rendered.push("Alt");
        }
        if modifiers & SHIFT_MODIFIER != 0 {
            rendered.push("Shift");
        }
        if modifiers & WIN_MODIFIER != 0 {
            rendered.push("Win");
        }
    }
    rendered.push(&key);
    rendered.into_iter().map(str::to_owned).collect()
}

#[must_use]
pub fn shortcut_keycaps(keys: &str) -> Vec<String> {
    shortcut_keycaps_on(keys, current_shortcut_platform())
}

#[must_use]
pub fn shortcut_label(keys: &str) -> String {
    shortcut_label_on(keys, current_shortcut_platform())
}

#[cfg(test)]
mod tests {
    use super::{
        ADD_TO_QUEUE_KEYS, CLOSE_PALETTE_KEYS, CYCLE_REPEAT_KEYS, FOCUS_SEARCH_KEYS,
        MENU_CONFIRM_KEYS, MENU_REMOVE_KEY, NEXT_FILTER_KEYS, NEXT_RESULT_KEYS, NEXT_TRACK_KEYS,
        OPEN_SETTINGS_KEYS, PLAY_NEXT_KEYS, PLAYBACK_SHORTCUTS, PREVIOUS_FILTER_KEYS,
        PREVIOUS_RESULT_KEYS, PREVIOUS_TRACK_KEYS, REFRESH_LIBRARY_KEYS, SEEK_BACKWARD_KEYS,
        SEEK_FORWARD_KEYS, SHORTCUTS, SHOW_ALBUMS_KEYS, SHOW_ARTISTS_KEYS, ShortcutPlatform,
        TOGGLE_MUTE_KEYS, TOGGLE_PLAYBACK_KEYS, TOGGLE_SHUFFLE_KEYS, TOGGLE_SIDEBAR_KEYS,
        VOLUME_DOWN_KEYS, VOLUME_UP_KEYS, current_shortcut_platform, shortcut_keycaps_on,
        shortcut_label, shortcut_label_on,
    };

    const MAC: ShortcutPlatform = ShortcutPlatform::Mac;
    const OTHER: ShortcutPlatform = ShortcutPlatform::Other;

    #[test]
    fn every_loom_shortcut_has_the_gpui_label_in_both_formats() {
        let cases: [(&str, &str, &str); 25] = [
            (FOCUS_SEARCH_KEYS, "⌘K", "Ctrl+K"),
            (SHOW_ALBUMS_KEYS, "⌘1", "Ctrl+1"),
            (SHOW_ARTISTS_KEYS, "⌘2", "Ctrl+2"),
            (TOGGLE_SIDEBAR_KEYS, "⌘B", "Ctrl+B"),
            (REFRESH_LIBRARY_KEYS, "F5", "F5"),
            (OPEN_SETTINGS_KEYS, "⌘,", "Ctrl+,"),
            (TOGGLE_PLAYBACK_KEYS, "Space", "Space"),
            (NEXT_TRACK_KEYS, "⌘→", "Ctrl+Right"),
            (PREVIOUS_TRACK_KEYS, "⌘←", "Ctrl+Left"),
            (SEEK_FORWARD_KEYS, "⇧→", "Shift+Right"),
            (SEEK_BACKWARD_KEYS, "⇧←", "Shift+Left"),
            (VOLUME_UP_KEYS, "⌘↑", "Ctrl+Up"),
            (VOLUME_DOWN_KEYS, "⌘↓", "Ctrl+Down"),
            (TOGGLE_MUTE_KEYS, "⇧⌘M", "Ctrl+Shift+M"),
            (TOGGLE_SHUFFLE_KEYS, "⌘S", "Ctrl+S"),
            (CYCLE_REPEAT_KEYS, "⇧⌘R", "Ctrl+Shift+R"),
            (PLAY_NEXT_KEYS, "⇧⌘N", "Ctrl+Shift+N"),
            (ADD_TO_QUEUE_KEYS, "⇧⌘A", "Ctrl+Shift+A"),
            (CLOSE_PALETTE_KEYS, "⎋", "Esc"),
            (MENU_CONFIRM_KEYS, "⏎", "Enter"),
            (NEXT_FILTER_KEYS, "Tab", "Tab"),
            (PREVIOUS_FILTER_KEYS, "⇧Tab", "Shift+Tab"),
            (PREVIOUS_RESULT_KEYS, "↑", "Up"),
            (NEXT_RESULT_KEYS, "↓", "Down"),
            (MENU_REMOVE_KEY.keys, "⌫", "Backspace"),
        ];
        for (keys, mac, other) in cases {
            assert_eq!(shortcut_label_on(keys, MAC), mac, "macOS {keys}");
            assert_eq!(shortcut_label_on(keys, OTHER), other, "other {keys}");
        }
    }

    #[test]
    fn keycaps_give_one_cap_per_key() {
        assert_eq!(shortcut_keycaps_on(NEXT_TRACK_KEYS, MAC), ["⌘", "→"]);
        assert_eq!(
            shortcut_keycaps_on(NEXT_TRACK_KEYS, OTHER),
            ["Ctrl", "Right"]
        );
    }

    #[test]
    fn shortcut_sections_keep_the_gpui_entries_and_order() {
        let entries = |shortcuts: &[super::Shortcut]| -> Vec<_> {
            shortcuts
                .iter()
                .map(|shortcut| (shortcut.label, shortcut.keys))
                .collect()
        };
        assert_eq!(
            entries(&SHORTCUTS),
            [
                ("Search music", "mod+k"),
                ("Show albums", "mod+1"),
                ("Show artists", "mod+2"),
                ("Collapse or expand the sidebar", "mod+b"),
                ("Refresh library", "f5"),
                ("Open settings", "mod+comma"),
                ("Close now playing", "escape"),
            ]
        );
        assert_eq!(
            entries(&PLAYBACK_SHORTCUTS),
            [
                ("Play or pause", "space"),
                ("Next track", "mod+right"),
                ("Previous track", "mod+left"),
                ("Seek forward", "shift+right"),
                ("Seek backward", "shift+left"),
                ("Volume up", "mod+up"),
                ("Volume down", "mod+down"),
                ("Mute", "mod+shift+m"),
                ("Shuffle", "mod+s"),
                ("Repeat", "mod+shift+r"),
            ]
        );
    }

    #[test]
    fn menu_keys_keep_their_exact_caps() {
        use super::{
            MENU_ADD_TO_PLAYLIST_KEY, MENU_ADD_TO_QUEUE_KEY, MENU_FAVORITE_KEY,
            MENU_GO_TO_ALBUM_KEY, MENU_GO_TO_ARTIST_KEY, MENU_PLAY_KEY, MENU_PLAY_NEXT_KEY,
            MENU_SHARE_KEY, MENU_START_MIX_KEY,
        };
        let expected = [
            (MENU_PLAY_KEY, "p", "P"),
            (MENU_PLAY_NEXT_KEY, "n", "N"),
            (MENU_ADD_TO_QUEUE_KEY, "q", "Q"),
            (MENU_ADD_TO_PLAYLIST_KEY, "a", "A"),
            (MENU_FAVORITE_KEY, "l", "L"),
            (MENU_GO_TO_ALBUM_KEY, "g", "G"),
            (MENU_GO_TO_ARTIST_KEY, "r", "R"),
            (MENU_START_MIX_KEY, "m", "M"),
            (MENU_SHARE_KEY, "s", "S"),
            (MENU_REMOVE_KEY, "backspace", "⌫"),
        ];
        for (menu_key, keys, cap) in expected {
            assert_eq!(menu_key.keys, keys, "{cap}");
            assert_eq!(menu_key.cap, cap, "{keys}");
        }
    }

    #[test]
    fn shortcut_label_formats_for_the_current_platform() {
        assert_eq!(
            shortcut_label(FOCUS_SEARCH_KEYS),
            shortcut_label_on(FOCUS_SEARCH_KEYS, current_shortcut_platform())
        );
    }
}
