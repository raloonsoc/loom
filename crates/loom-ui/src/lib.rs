#[cfg(test)]
pub mod fixtures;

mod app_menu;
mod background;
mod cover_cache;
mod custom_covers;
mod icons;
mod kept_covers;
mod kept_library;
mod keymap;
mod listening_history;
mod lyrics_index;
mod music_library;
mod page_picture;
mod playback;
mod playback_format;
mod playlist_covers;
mod playlist_sorts;
mod scrobble_backlog;
mod server_connector;
mod settings_store;
mod shell;
mod startup_failure;
mod system_media;
mod text_field;
mod theme;
mod updater;
mod visual;
mod window_material;

pub use app_menu::{SETTINGS_LABEL, settings_item};
pub use background::{
    Background, Change, Executor, Job, Listener, Task, ThreadExecutor, Tick, Wait,
};
pub use cover_cache::{CoverArea, CoverCache, CoverColors, CoverTint, MOST_COLORS};
pub(crate) use cover_cache::{CoverTones, extract_colors};
pub use custom_covers::{CoverRejected, CustomCovers};
pub use icons::{IconName, LOGO};
pub use kept_covers::KeptCovers;
pub use kept_library::KeptLibrary;
pub use keymap::*;
pub use listening_history::{ListeningHistory, ServerHistory};
pub use lyrics_index::{LyricsIndex, ServerLyricsIndex};
pub use music_library::MusicLibrary;
pub use playback::{Playback, PlaybackControl};
pub use playlist_covers::{PlaylistCovers, ServerPlaylistCovers};
pub use playlist_sorts::{PlaylistSorts, ServerPlaylistSorts};
pub use scrobble_backlog::{ScrobbleBacklog, ServerBacklog};
pub use server_connector::{ConnectError, ServerConnector, ServerLink, Session, SubsonicConnector};
pub use settings_store::SettingsStore;
pub use shell::{
    AlbumFilter, AlbumList, AlbumLoad, AlbumPage, AlbumSubtitle, ArtistPage, Breadcrumb, Browser,
    ConnectFailure, ConnectForm, ConnectStatus, FilteredPage, LIBRARY_REFRESH_INTERVAL,
    LibraryContent, LibraryExtras, LibraryScan, LibraryView, MediaSource, MenuTarget, MixSeed,
    MusicFolders, NativeWindowError, Notice, Page, PageId, PageScroll, PlaylistEntry, PlaylistPage,
    RowEditing, SCAN_POLL_INTERVAL, Screen, SettingsSection, Shell, Startup, TableEdit, Tile,
    TileShape, TileStyle, TrackListing, TrackTable, ViewPage, app, render_cover, tile_width,
};
pub use startup_failure::{StartupFailure, StartupFailureWindow, startup_failure_app};
pub use system_media::{MediaSessionPort, SystemMedia};
pub use text_field::text_field;
pub use theme::{
    ActiveTheme, Appearance, BackdropInk, ButtonColors, ContrastLevel, ContrastTheme, DARK,
    FONT_FAMILIES, FONTS, GlassFinish, InputColors, LIGHT, MONO_FONT_FAMILY, Palette, Rgba,
    UI_FONT_FAMILY, Veil, accent_color, contrast, darken, hue_color, lighten, luminance, mix,
    over_backdrop, readable_on, veil, with_accent,
};
pub use updater::Updater;

pub use visual::*;
