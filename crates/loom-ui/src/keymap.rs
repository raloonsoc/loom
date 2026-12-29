mod actions;
mod shortcuts;

use rune::Keymap;

pub use actions::*;
pub use shortcuts::*;

pub const APP_SHELL_CONTEXT: &str = "AppShell";
pub const COMMAND_PALETTE_CONTEXT: &str = "CommandPalette";
pub const PALETTE_INPUT_CONTEXT: &str = "CommandPalette && Input";
pub const ACTION_MENU_CONTEXT: &str = "ActionMenu";
pub const PLAYBACK_CONTEXT: &str = "AppShell && !Input";
pub const INPUT_CONTEXT: &str = "Input";

#[must_use]
pub fn keymap() -> Keymap {
    Keymap::new()
        .bind_action_when::<ShowAlbums>(SHOW_ALBUMS_KEYS, APP_SHELL_CONTEXT)
        .bind_action_when::<ShowArtists>(SHOW_ARTISTS_KEYS, APP_SHELL_CONTEXT)
        .bind_action_when::<OpenSettings>(OPEN_SETTINGS_KEYS, APP_SHELL_CONTEXT)
        .bind_action_when::<Quit>(QUIT_KEYS, APP_SHELL_CONTEXT)
        .bind_action_when::<OpenCommandPalette>(FOCUS_SEARCH_KEYS, APP_SHELL_CONTEXT)
        .bind_action_when::<ToggleSidebar>(TOGGLE_SIDEBAR_KEYS, APP_SHELL_CONTEXT)
        .bind_action_when::<RefreshLibrary>(REFRESH_LIBRARY_KEYS, APP_SHELL_CONTEXT)
        .bind_action_when::<RefreshLibrary>(REFRESH_LIBRARY_ALTERNATE_KEYS, APP_SHELL_CONTEXT)
        .bind_action_when::<CloseCommandPalette>(CLOSE_PALETTE_KEYS, COMMAND_PALETTE_CONTEXT)
        .bind_action_when::<NextPaletteFilter>(NEXT_FILTER_KEYS, COMMAND_PALETTE_CONTEXT)
        .bind_action_when::<PreviousPaletteFilter>(PREVIOUS_FILTER_KEYS, COMMAND_PALETTE_CONTEXT)
        .bind_action_when::<PaletteStartRadio>(START_RADIO_KEYS, COMMAND_PALETTE_CONTEXT)
        .bind_action_when::<PalettePlayNext>(PLAY_NEXT_KEYS, COMMAND_PALETTE_CONTEXT)
        .bind_action_when::<PaletteAddToQueue>(ADD_TO_QUEUE_KEYS, COMMAND_PALETTE_CONTEXT)
        .bind_action_when::<SelectNextResult>(NEXT_RESULT_KEYS, PALETTE_INPUT_CONTEXT)
        .bind_action_when::<SelectPreviousResult>(PREVIOUS_RESULT_KEYS, PALETTE_INPUT_CONTEXT)
        .bind_action_when::<MenuUp>(MENU_UP_KEYS, ACTION_MENU_CONTEXT)
        .bind_action_when::<MenuDown>(MENU_DOWN_KEYS, ACTION_MENU_CONTEXT)
        .bind_action_when::<MenuConfirm>(MENU_CONFIRM_KEYS, ACTION_MENU_CONTEXT)
        .bind_action_when::<MenuBack>(MENU_BACK_KEYS, ACTION_MENU_CONTEXT)
        .bind_action_when::<MenuBack>(MENU_LEFT_KEYS, ACTION_MENU_CONTEXT)
        .bind_action_when::<MenuPlay>(MENU_PLAY_KEY.keys, ACTION_MENU_CONTEXT)
        .bind_action_when::<MenuPlayNext>(MENU_PLAY_NEXT_KEY.keys, ACTION_MENU_CONTEXT)
        .bind_action_when::<MenuAddToQueue>(MENU_ADD_TO_QUEUE_KEY.keys, ACTION_MENU_CONTEXT)
        .bind_action_when::<MenuAddToPlaylist>(MENU_ADD_TO_PLAYLIST_KEY.keys, ACTION_MENU_CONTEXT)
        .bind_action_when::<MenuFavorite>(MENU_FAVORITE_KEY.keys, ACTION_MENU_CONTEXT)
        .bind_action_when::<MenuGoToAlbum>(MENU_GO_TO_ALBUM_KEY.keys, ACTION_MENU_CONTEXT)
        .bind_action_when::<MenuGoToArtist>(MENU_GO_TO_ARTIST_KEY.keys, ACTION_MENU_CONTEXT)
        .bind_action_when::<MenuStartMix>(MENU_START_MIX_KEY.keys, ACTION_MENU_CONTEXT)
        .bind_action_when::<MenuShare>(MENU_SHARE_KEY.keys, ACTION_MENU_CONTEXT)
        .bind_action_when::<MenuRemove>(MENU_REMOVE_KEY.keys, ACTION_MENU_CONTEXT)
        .bind_action_when::<TogglePlayback>(TOGGLE_PLAYBACK_KEYS, PLAYBACK_CONTEXT)
        .bind_action_when::<NextTrack>(NEXT_TRACK_KEYS, PLAYBACK_CONTEXT)
        .bind_action_when::<PreviousTrack>(PREVIOUS_TRACK_KEYS, PLAYBACK_CONTEXT)
        .bind_action_when::<SeekForward>(SEEK_FORWARD_KEYS, PLAYBACK_CONTEXT)
        .bind_action_when::<SeekBackward>(SEEK_BACKWARD_KEYS, PLAYBACK_CONTEXT)
        .bind_action_when::<VolumeUp>(VOLUME_UP_KEYS, PLAYBACK_CONTEXT)
        .bind_action_when::<VolumeDown>(VOLUME_DOWN_KEYS, PLAYBACK_CONTEXT)
        .bind_action_when::<ToggleMute>(TOGGLE_MUTE_KEYS, PLAYBACK_CONTEXT)
        .bind_action_when::<ToggleShuffle>(TOGGLE_SHUFFLE_KEYS, PLAYBACK_CONTEXT)
        .bind_action_when::<CycleRepeat>(CYCLE_REPEAT_KEYS, PLAYBACK_CONTEXT)
        .bind_action_when::<CloseNowPlaying>(CLOSE_NOW_PLAYING_KEYS, PLAYBACK_CONTEXT)
}
