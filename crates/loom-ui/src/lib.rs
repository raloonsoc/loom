#[cfg(test)]
pub mod fixtures;

mod app_menu;
mod app_shell;
mod assets;
mod keymap;
mod lyrics_index;
mod music_library;
mod playback;
mod playback_format;
mod playlist_covers;
mod scrobble_backlog;
mod server_connector;
mod settings_store;
mod system_media;
mod theme;
mod updater;
mod window_material;

pub use app_menu::set_app_menus;
pub use app_shell::{AppShell, Startup, shell_window_options};
pub use assets::AppAssets;
pub use keymap::{ShowAlbums, ShowArtists, bind_keys};
pub use lyrics_index::{LyricsIndex, ServerLyricsIndex};
pub use music_library::MusicLibrary;
pub use playback::{Playback, PlaybackControl};
pub use playlist_covers::{PlaylistCovers, ServerPlaylistCovers};
pub use scrobble_backlog::{ScrobbleBacklog, ServerBacklog};
pub use server_connector::{ConnectError, ServerConnector, Session, SubsonicConnector};
pub use settings_store::SettingsStore;
pub use system_media::{MediaSessionPort, SystemMedia};
pub use theme::{UI_FONT_FAMILY, register_fonts};
pub use updater::Updater;
