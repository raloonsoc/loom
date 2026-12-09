use std::rc::Rc;

use gpui_kit::component::kbd::Kbd;
use gpui_kit::{Action, App, KeyBinding, KeyBindingContextPredicate, Keystroke, actions};

actions!(
    loom,
    [
        ShowAlbums,
        ShowArtists,
        OpenSettings,
        OpenCommandPalette,
        CloseCommandPalette,
        NextPaletteFilter,
        PreviousPaletteFilter,
        SelectNextResult,
        SelectPreviousResult,
        PaletteStartRadio,
        PalettePlayNext,
        PaletteAddToQueue,
        RefreshLibrary,
        CloseWindow,
        Quit,
        MenuUp,
        MenuDown,
        MenuConfirm,
        MenuBack,
        MenuPlay,
        MenuPlayNext,
        MenuAddToQueue,
        MenuAddToPlaylist,
        MenuFavorite,
        MenuGoToAlbum,
        MenuGoToArtist,
        MenuStartMix,
        MenuShare,
        MenuRemove,
        TogglePlayback,
        NextTrack,
        PreviousTrack,
        SeekForward,
        SeekBackward,
        VolumeUp,
        VolumeDown,
        ToggleMute,
        ToggleShuffle,
        CycleRepeat
    ]
);

pub(crate) const APP_SHELL_CONTEXT: &str = "AppShell";
pub(crate) const SHOW_ALBUMS_KEYS: &str = "secondary-1";
pub(crate) const SHOW_ARTISTS_KEYS: &str = "secondary-2";
pub(crate) const OPEN_SETTINGS_KEYS: &str = "secondary-,";
const QUIT_KEYS: &str = "secondary-q";
pub(crate) const FOCUS_SEARCH_KEYS: &str = "secondary-k";
pub(crate) const REFRESH_LIBRARY_KEYS: &str = "f5";
pub(crate) const REFRESH_LIBRARY_ALTERNATE_KEYS: &str = "secondary-r";
pub(crate) const COMMAND_PALETTE_CONTEXT: &str = "CommandPalette";
pub(crate) const CLOSE_PALETTE_KEYS: &str = "escape";
pub(crate) const NEXT_FILTER_KEYS: &str = "tab";
pub(crate) const PREVIOUS_FILTER_KEYS: &str = "shift-tab";
const PALETTE_INPUT_CONTEXT: &str = "CommandPalette > Input";
pub(crate) const NEXT_RESULT_KEYS: &str = "down";
pub(crate) const PREVIOUS_RESULT_KEYS: &str = "up";
pub(crate) const START_RADIO_KEYS: &str = "secondary-r";
pub(crate) const PLAY_NEXT_KEYS: &str = "secondary-shift-n";
pub(crate) const ADD_TO_QUEUE_KEYS: &str = "secondary-shift-a";
pub(crate) const ACTION_MENU_CONTEXT: &str = "ActionMenu";
const PLAYBACK_CONTEXT: &str = "AppShell && !Input";
pub(crate) const TOGGLE_PLAYBACK_KEYS: &str = "space";
pub(crate) const NEXT_TRACK_KEYS: &str = "secondary-right";
pub(crate) const PREVIOUS_TRACK_KEYS: &str = "secondary-left";
pub(crate) const SEEK_FORWARD_KEYS: &str = "shift-right";
pub(crate) const SEEK_BACKWARD_KEYS: &str = "shift-left";
pub(crate) const VOLUME_UP_KEYS: &str = "secondary-up";
pub(crate) const VOLUME_DOWN_KEYS: &str = "secondary-down";
pub(crate) const TOGGLE_MUTE_KEYS: &str = "secondary-shift-m";
pub(crate) const TOGGLE_SHUFFLE_KEYS: &str = "secondary-s";
pub(crate) const CYCLE_REPEAT_KEYS: &str = "secondary-shift-r";

const MENU_UP_KEYS: &str = "up";
const MENU_DOWN_KEYS: &str = "down";
const MENU_CONFIRM_KEYS: &str = "enter";
const MENU_BACK_KEYS: &str = "escape";
const MENU_LEFT_KEYS: &str = "left";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MenuKey {
    pub(crate) keys: &'static str,
    pub(crate) cap: &'static str,
}

pub(crate) const MENU_PLAY_KEY: MenuKey = MenuKey {
    keys: "p",
    cap: "P",
};
pub(crate) const MENU_PLAY_NEXT_KEY: MenuKey = MenuKey {
    keys: "n",
    cap: "N",
};
pub(crate) const MENU_ADD_TO_QUEUE_KEY: MenuKey = MenuKey {
    keys: "q",
    cap: "Q",
};
pub(crate) const MENU_ADD_TO_PLAYLIST_KEY: MenuKey = MenuKey {
    keys: "a",
    cap: "A",
};
pub(crate) const MENU_FAVORITE_KEY: MenuKey = MenuKey {
    keys: "l",
    cap: "L",
};
pub(crate) const MENU_GO_TO_ALBUM_KEY: MenuKey = MenuKey {
    keys: "g",
    cap: "G",
};
pub(crate) const MENU_GO_TO_ARTIST_KEY: MenuKey = MenuKey {
    keys: "r",
    cap: "R",
};
pub(crate) const MENU_START_MIX_KEY: MenuKey = MenuKey {
    keys: "m",
    cap: "M",
};
pub(crate) const MENU_SHARE_KEY: MenuKey = MenuKey {
    keys: "s",
    cap: "S",
};
pub(crate) const MENU_REMOVE_KEY: MenuKey = MenuKey {
    keys: "backspace",
    cap: "⌫",
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shortcut {
    pub(crate) label: &'static str,
    pub(crate) keys: &'static str,
}

pub(crate) const SHORTCUTS: [Shortcut; 5] = [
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
        label: "Refresh library",
        keys: REFRESH_LIBRARY_KEYS,
    },
    Shortcut {
        label: "Open settings",
        keys: OPEN_SETTINGS_KEYS,
    },
];

pub(crate) const PLAYBACK_SHORTCUTS: [Shortcut; 10] = [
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

pub(crate) fn shortcut_label(keys: &str, cx: &App) -> String {
    match Keystroke::parse_with_os(keys, cx.platform_info().os) {
        Ok(keystroke) => Kbd::format(&keystroke),
        Err(error) => {
            tracing::warn!(%error, keys, "a shortcut could not be shown");
            keys.to_owned()
        }
    }
}

/// # Errors
///
/// Returns an error if a keystroke or the key context cannot be parsed.
pub fn bind_keys(cx: &mut App) -> gpui_kit::Result<()> {
    let context = Rc::new(KeyBindingContextPredicate::parse(APP_SHELL_CONTEXT)?);
    let palette = Rc::new(KeyBindingContextPredicate::parse(COMMAND_PALETTE_CONTEXT)?);
    let palette_input = Rc::new(KeyBindingContextPredicate::parse(PALETTE_INPUT_CONTEXT)?);
    let menu = Rc::new(KeyBindingContextPredicate::parse(ACTION_MENU_CONTEXT)?);
    let playback = Rc::new(KeyBindingContextPredicate::parse(PLAYBACK_CONTEXT)?);
    let actions: [(&str, Box<dyn Action>, &Rc<KeyBindingContextPredicate>); 40] = [
        (SHOW_ALBUMS_KEYS, Box::new(ShowAlbums), &context),
        (SHOW_ARTISTS_KEYS, Box::new(ShowArtists), &context),
        (OPEN_SETTINGS_KEYS, Box::new(OpenSettings), &context),
        (QUIT_KEYS, Box::new(Quit), &context),
        (FOCUS_SEARCH_KEYS, Box::new(OpenCommandPalette), &context),
        (REFRESH_LIBRARY_KEYS, Box::new(RefreshLibrary), &context),
        (
            REFRESH_LIBRARY_ALTERNATE_KEYS,
            Box::new(RefreshLibrary),
            &context,
        ),
        (CLOSE_PALETTE_KEYS, Box::new(CloseCommandPalette), &palette),
        (NEXT_FILTER_KEYS, Box::new(NextPaletteFilter), &palette),
        (
            PREVIOUS_FILTER_KEYS,
            Box::new(PreviousPaletteFilter),
            &palette,
        ),
        (START_RADIO_KEYS, Box::new(PaletteStartRadio), &palette),
        (PLAY_NEXT_KEYS, Box::new(PalettePlayNext), &palette),
        (ADD_TO_QUEUE_KEYS, Box::new(PaletteAddToQueue), &palette),
        (NEXT_RESULT_KEYS, Box::new(SelectNextResult), &palette_input),
        (
            PREVIOUS_RESULT_KEYS,
            Box::new(SelectPreviousResult),
            &palette_input,
        ),
        (MENU_UP_KEYS, Box::new(MenuUp), &menu),
        (MENU_DOWN_KEYS, Box::new(MenuDown), &menu),
        (MENU_CONFIRM_KEYS, Box::new(MenuConfirm), &menu),
        (MENU_BACK_KEYS, Box::new(MenuBack), &menu),
        (MENU_LEFT_KEYS, Box::new(MenuBack), &menu),
        (MENU_PLAY_KEY.keys, Box::new(MenuPlay), &menu),
        (MENU_PLAY_NEXT_KEY.keys, Box::new(MenuPlayNext), &menu),
        (MENU_ADD_TO_QUEUE_KEY.keys, Box::new(MenuAddToQueue), &menu),
        (
            MENU_ADD_TO_PLAYLIST_KEY.keys,
            Box::new(MenuAddToPlaylist),
            &menu,
        ),
        (MENU_FAVORITE_KEY.keys, Box::new(MenuFavorite), &menu),
        (MENU_GO_TO_ALBUM_KEY.keys, Box::new(MenuGoToAlbum), &menu),
        (MENU_GO_TO_ARTIST_KEY.keys, Box::new(MenuGoToArtist), &menu),
        (MENU_START_MIX_KEY.keys, Box::new(MenuStartMix), &menu),
        (MENU_SHARE_KEY.keys, Box::new(MenuShare), &menu),
        (MENU_REMOVE_KEY.keys, Box::new(MenuRemove), &menu),
        (TOGGLE_PLAYBACK_KEYS, Box::new(TogglePlayback), &playback),
        (NEXT_TRACK_KEYS, Box::new(NextTrack), &playback),
        (PREVIOUS_TRACK_KEYS, Box::new(PreviousTrack), &playback),
        (SEEK_FORWARD_KEYS, Box::new(SeekForward), &playback),
        (SEEK_BACKWARD_KEYS, Box::new(SeekBackward), &playback),
        (VOLUME_UP_KEYS, Box::new(VolumeUp), &playback),
        (VOLUME_DOWN_KEYS, Box::new(VolumeDown), &playback),
        (TOGGLE_MUTE_KEYS, Box::new(ToggleMute), &playback),
        (TOGGLE_SHUFFLE_KEYS, Box::new(ToggleShuffle), &playback),
        (CYCLE_REPEAT_KEYS, Box::new(CycleRepeat), &playback),
    ];
    let bindings = actions
        .into_iter()
        .map(|(keys, action, context)| {
            KeyBinding::load(keys, action, Some(Rc::clone(context)), false, None, cx)
        })
        .collect::<Result<Vec<_>, _>>()?;

    cx.bind_keys(bindings);
    Ok(())
}
