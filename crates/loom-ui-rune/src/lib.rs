mod app_menu;
mod keymap;
mod shell;
mod text_field;
mod window_material;

#[path = "../../loom-ui/src"]
mod shared {
    pub(crate) mod lyrics_index;
    pub(crate) mod music_library;
    pub(crate) mod playback;
    pub(crate) mod playlist_covers;
    pub(crate) mod scrobble_backlog;
    pub(crate) mod server_connector;
    pub(crate) mod settings_store;
    pub(crate) mod system_media;
    pub(crate) mod updater;
}

pub(crate) use shared::{lyrics_index, music_library, playback, playlist_covers, scrobble_backlog};

pub use app_menu::{SETTINGS_LABEL, SETTINGS_SHORTCUT, add_app_menu, settings_item};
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
pub use shell::{NativeWindowError, SaveJob, Shell, app};
pub use text_field::text_field;
