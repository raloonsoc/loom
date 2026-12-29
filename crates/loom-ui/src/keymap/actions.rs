macro_rules! define_actions {
    ($($name:ident => $id:literal),* $(,)?) => {
        $(
            #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
            pub struct $name;

            impl rune::Action for $name {
                const ID: &'static str = $id;
            }
        )*
    };
}

define_actions! {
    ShowAlbums => "loom.show-albums",
    ShowArtists => "loom.show-artists",
    OpenSettings => "loom.open-settings",
    OpenCommandPalette => "loom.open-command-palette",
    CloseCommandPalette => "loom.close-command-palette",
    NextPaletteFilter => "loom.next-palette-filter",
    PreviousPaletteFilter => "loom.previous-palette-filter",
    SelectNextResult => "loom.select-next-result",
    SelectPreviousResult => "loom.select-previous-result",
    PaletteStartRadio => "loom.palette-start-radio",
    PalettePlayNext => "loom.palette-play-next",
    PaletteAddToQueue => "loom.palette-add-to-queue",
    ToggleSidebar => "loom.toggle-sidebar",
    RefreshLibrary => "loom.refresh-library",
    Quit => "loom.quit",
    MenuUp => "loom.menu-up",
    MenuDown => "loom.menu-down",
    MenuConfirm => "loom.menu-confirm",
    MenuBack => "loom.menu-back",
    MenuPlay => "loom.menu-play",
    MenuPlayNext => "loom.menu-play-next",
    MenuAddToQueue => "loom.menu-add-to-queue",
    MenuAddToPlaylist => "loom.menu-add-to-playlist",
    MenuFavorite => "loom.menu-favorite",
    MenuGoToAlbum => "loom.menu-go-to-album",
    MenuGoToArtist => "loom.menu-go-to-artist",
    MenuStartMix => "loom.menu-start-mix",
    MenuShare => "loom.menu-share",
    MenuRemove => "loom.menu-remove",
    TogglePlayback => "loom.toggle-playback",
    NextTrack => "loom.next-track",
    PreviousTrack => "loom.previous-track",
    SeekForward => "loom.seek-forward",
    SeekBackward => "loom.seek-backward",
    VolumeUp => "loom.volume-up",
    VolumeDown => "loom.volume-down",
    ToggleMute => "loom.toggle-mute",
    ToggleShuffle => "loom.toggle-shuffle",
    CycleRepeat => "loom.cycle-repeat",
    CloseNowPlaying => "loom.close-now-playing",
}
