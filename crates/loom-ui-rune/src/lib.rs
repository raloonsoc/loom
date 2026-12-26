#[cfg(test)]
pub use shared::fixtures;

mod app_menu;
mod background;
mod cover_cache;
mod custom_covers;
mod icons;
mod keymap;
mod shell;
mod text_field;
mod theme;
mod visual;
mod window_material;

#[path = "../../loom-ui/src"]
mod shared {
    #[cfg(test)]
    pub mod fixtures;
    pub(crate) mod lyrics_index;
    pub(crate) mod music_library;
    pub(crate) mod playback;
    pub(crate) mod playback_format;
    pub(crate) mod playlist_covers;
    pub(crate) mod scrobble_backlog;
    pub(crate) mod server_connector;
    pub(crate) mod settings_store;
    pub(crate) mod system_media;
    pub(crate) mod updater;
}

pub(crate) use shared::{lyrics_index, music_library, playback, playlist_covers, scrobble_backlog};

pub use app_menu::{SETTINGS_LABEL, settings_item};
pub use background::{Background, Change, Executor, Job, Task, ThreadExecutor, Tick};
pub use cover_cache::{CoverArea, CoverCache, CoverColors, CoverTint, MOST_COLORS};
pub use custom_covers::{CoverRejected, CustomCovers};
pub use icons::{IconName, LOGO};
pub use keymap::*;
pub use shared::lyrics_index::{LyricsIndex, ServerLyricsIndex};
pub use shared::music_library::MusicLibrary;
pub use shared::playback::{Playback, PlaybackControl};
pub use shared::playlist_covers::{PlaylistCovers, ServerPlaylistCovers};
pub use shared::scrobble_backlog::{ScrobbleBacklog, ServerBacklog};
pub use shared::server_connector::{ConnectError, ServerConnector, Session, SubsonicConnector};
pub use shared::settings_store::SettingsStore;
pub use shared::system_media::{MediaSessionPort, SystemMedia};
pub use shared::updater::Updater;
pub use shell::{
    AlbumFilter, AlbumList, AlbumLoad, AlbumPage, AlbumSubtitle, ArtistPage, Breadcrumb, Browser,
    ConnectFailure, ConnectForm, ConnectStatus, FilteredPage, LIBRARY_REFRESH_INTERVAL,
    LibraryContent, LibraryExtras, LibraryScan, LibraryView, MediaSource, MenuTarget, MixSeed,
    MusicFolders, NativeWindowError, Notice, Page, PageId, PageScroll, PlaylistEntry, PlaylistPage,
    RowEditing, SCAN_POLL_INTERVAL, Screen, SettingsSection, Shell, Startup, TableEdit,
    TableHeight, Tile, TileShape, TileStyle, TrackTable, ViewPage, app, render_cover, tile_width,
};
pub use text_field::text_field;
pub use theme::{
    ActiveTheme, Appearance, ButtonColors, DARK, FONT_FAMILIES, FONTS, InputColors, LIGHT,
    MONO_FONT_FAMILY, Palette, Rgba, UI_FONT_FAMILY, Veil, accent_color, backdrop_tone, contrast,
    darken, hue_color, lighten, luminance, mix, over_backdrop, readable_on, veil, with_accent,
};

pub use visual::*;
