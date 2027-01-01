use loom_domain::{Crossfade, Decibels, Normalization, PanelShare, Settings, Volume};
use rusqlite::OptionalExtension;

use crate::database::Database;
use crate::error::{CacheError, InvalidRow};

const SELECT_SETTINGS: &str = "SELECT theme, volume, mode_memory, shuffle, repeat, start_view, \
     window_material, accent, motion, album_sort, album_layout, stream_quality, normalization, \
     preamp, update_channel, spatial_audio, history_recording, sidebar, contrast, \
     now_playing_panel, crossfade \
     FROM settings WHERE id = 1";
const UPSERT_SETTINGS: &str = "INSERT INTO settings \
     (id, theme, volume, mode_memory, shuffle, repeat, start_view, window_material, accent, \
     motion, album_sort, album_layout, stream_quality, normalization, preamp, update_channel, \
     spatial_audio, history_recording, sidebar, contrast, now_playing_panel, crossfade) \
     VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, \
     ?19, ?20, ?21) \
     ON CONFLICT (id) DO UPDATE SET theme = excluded.theme, volume = excluded.volume, \
     mode_memory = excluded.mode_memory, shuffle = excluded.shuffle, \
     repeat = excluded.repeat, start_view = excluded.start_view, \
     window_material = excluded.window_material, accent = excluded.accent, \
     motion = excluded.motion, album_sort = excluded.album_sort, \
     album_layout = excluded.album_layout, stream_quality = excluded.stream_quality, \
     normalization = excluded.normalization, preamp = excluded.preamp, \
     update_channel = excluded.update_channel, spatial_audio = excluded.spatial_audio, \
     history_recording = excluded.history_recording, sidebar = excluded.sidebar, \
     contrast = excluded.contrast, now_playing_panel = excluded.now_playing_panel, \
     crossfade = excluded.crossfade";

struct SettingsRow {
    theme: String,
    volume: u8,
    mode_memory: String,
    shuffle: String,
    repeat: String,
    start_view: String,
    window_material: String,
    accent: String,
    motion: String,
    album_sort: String,
    album_layout: String,
    stream_quality: String,
    normalization: String,
    preamp: f32,
    update_channel: String,
    spatial_audio: String,
    history_recording: String,
    sidebar: String,
    contrast: String,
    now_playing_panel: Option<f32>,
    crossfade: u8,
}

impl TryFrom<SettingsRow> for Settings {
    type Error = InvalidRow;

    fn try_from(row: SettingsRow) -> Result<Self, Self::Error> {
        Ok(Self {
            theme: row.theme.parse()?,
            volume: Volume::try_from(row.volume)?,
            mode_memory: row.mode_memory.parse()?,
            shuffle: row.shuffle.parse()?,
            repeat: row.repeat.parse()?,
            start_view: row.start_view.parse()?,
            window_material: row.window_material.parse()?,
            accent: row.accent.parse()?,
            motion: row.motion.parse()?,
            album_sort: row.album_sort.parse()?,
            album_layout: row.album_layout.parse()?,
            stream_quality: row.stream_quality.parse()?,
            normalization: Normalization {
                mode: row.normalization.parse()?,
                preamp: Decibels::try_from(row.preamp)?,
            },
            update_channel: row.update_channel.parse()?,
            spatial_audio: row.spatial_audio.parse()?,
            history_recording: row.history_recording.parse()?,
            sidebar: row.sidebar.parse()?,
            contrast: row.contrast.parse()?,
            now_playing_panel: row
                .now_playing_panel
                .map(PanelShare::try_from)
                .transpose()?,
            crossfade: Crossfade::try_from(row.crossfade)?,
        })
    }
}

impl Database {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the query fails or the stored row holds a
    /// value the domain does not accept.
    #[tracing::instrument(skip_all)]
    pub fn settings(&self) -> Result<Settings, CacheError> {
        let row = self
            .connection
            .query_row(SELECT_SETTINGS, [], |row| {
                Ok(SettingsRow {
                    theme: row.get(0)?,
                    volume: row.get(1)?,
                    mode_memory: row.get(2)?,
                    shuffle: row.get(3)?,
                    repeat: row.get(4)?,
                    start_view: row.get(5)?,
                    window_material: row.get(6)?,
                    accent: row.get(7)?,
                    motion: row.get(8)?,
                    album_sort: row.get(9)?,
                    album_layout: row.get(10)?,
                    stream_quality: row.get(11)?,
                    normalization: row.get(12)?,
                    preamp: row.get(13)?,
                    update_channel: row.get(14)?,
                    spatial_audio: row.get(15)?,
                    history_recording: row.get(16)?,
                    sidebar: row.get(17)?,
                    contrast: row.get(18)?,
                    now_playing_panel: row.get(19)?,
                    crossfade: row.get(20)?,
                })
            })
            .optional()?;

        row.map_or_else(
            || Ok(Settings::default()),
            |row| Settings::try_from(row).map_err(CacheError::from),
        )
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the write fails.
    #[tracing::instrument(skip_all)]
    pub fn save_settings(&self, settings: &Settings) -> Result<(), CacheError> {
        self.connection.execute(
            UPSERT_SETTINGS,
            rusqlite::params![
                settings.theme.to_string(),
                settings.volume.percent(),
                settings.mode_memory.to_string(),
                settings.shuffle.to_string(),
                settings.repeat.to_string(),
                settings.start_view.to_string(),
                settings.window_material.to_string(),
                settings.accent.to_string(),
                settings.motion.to_string(),
                settings.album_sort.to_string(),
                settings.album_layout.to_string(),
                settings.stream_quality.to_string(),
                settings.normalization.mode.to_string(),
                f64::from(settings.normalization.preamp.value()),
                settings.update_channel.to_string(),
                settings.spatial_audio.to_string(),
                settings.history_recording.to_string(),
                settings.sidebar.to_string(),
                settings.contrast.to_string(),
                settings
                    .now_playing_panel
                    .map(|share| f64::from(share.fraction())),
                settings.crossfade.seconds(),
            ],
        )?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use loom_domain::{
        AccentColor, AlbumLayout, AlbumSort, Bitrate, ContrastPreference, Crossfade, Decibels,
        HexColor, HistoryRecording, ModeMemory, MotionPreference, Normalization, NormalizationMode,
        PanelShare, RepeatMode, Settings, ShuffleMode, SidebarMode, SpatialAudio, StartView,
        StreamFormat, StreamQuality, Theme, UpdateChannel, Volume, WindowMaterial,
    };
    use rusqlite::Connection;

    use super::Database;
    use crate::error::CacheError;
    use crate::migration::{MIGRATIONS, migrate};
    use crate::test_support::TemporaryDatabase;

    const HALF_VOLUME: u8 = 50;
    const CREATE_VERSION_ONE: &str = include_str!("migrations/0001_create_servers.sql");
    const INSERT_SERVER: &str = "INSERT INTO servers (id, url, username) \
         VALUES ('server-1', 'https://music.example.com', 'alice')";
    const CREATE_VERSION_TWO: &str = include_str!("migrations/0002_create_settings.sql");
    const INSERT_DARK_VERSION_TWO: &str = "INSERT INTO settings \
         (id, theme, volume, mode_memory, shuffle, repeat, start_view) \
         VALUES (1, 'dark', 100, 'forget', 'off', 'off', 'albums')";
    const CREATE_VERSION_THREE: &str = include_str!("migrations/0003_add_window_material.sql");
    const CREATE_VERSION_FOUR: &str = include_str!("migrations/0004_add_accent.sql");
    const CREATE_VERSION_FIVE: &str = include_str!("migrations/0005_add_motion.sql");
    const CREATE_VERSION_SIX: &str = include_str!("migrations/0006_add_album_view.sql");
    const CREATE_VERSION_SEVEN: &str = include_str!("migrations/0007_create_pending_scrobbles.sql");
    const CREATE_VERSION_EIGHT: &str = include_str!("migrations/0008_add_stream_quality.sql");
    const INSERT_ALBUMS_START_VIEW: &str = "INSERT INTO settings          (id, theme, volume, mode_memory, shuffle, repeat, start_view)          VALUES (1, 'system', 100, 'forget', 'off', 'off', 'albums')";
    const MICA_SCHEMA: usize = 12;
    const SCHEMA_BEFORE_CHANNELS: usize = 14;
    const SCHEMA_BEFORE_SPATIAL_AUDIO: usize = 15;
    const SCHEMA_BEFORE_HISTORY_RECORDING: usize = 17;
    const SCHEMA_BEFORE_SIDEBAR: usize = 18;
    const SCHEMA_BEFORE_CONTRAST: usize = 19;
    const SCHEMA_BEFORE_PANEL_SHARE: usize = 20;
    const SCHEMA_BEFORE_CROSSFADE: usize = 21;
    const SIX_SECONDS: u8 = 6;
    const INSERT_UNKNOWN_THEME: &str = "INSERT INTO settings \
         (id, theme, volume, mode_memory, shuffle, repeat, start_view) \
         VALUES (1, 'sepia', 100, 'forget', 'off', 'off', 'albums')";

    fn customised() -> Result<Settings, Box<dyn Error>> {
        Ok(Settings {
            theme: Theme::Dark,
            volume: Volume::try_from(HALF_VOLUME)?,
            mode_memory: ModeMemory::Remember,
            shuffle: ShuffleMode::On,
            repeat: RepeatMode::One,
            start_view: StartView::Artists,
            window_material: WindowMaterial::Glass,
            accent: AccentColor::Custom("#ff00aa".parse::<HexColor>()?),
            motion: MotionPreference::Always,
            album_sort: AlbumSort::RecentlyAdded,
            album_layout: AlbumLayout::List,
            stream_quality: StreamQuality::Capped {
                bitrate: Bitrate::KBPS_128,
                format: StreamFormat::Opus,
            },
            normalization: Normalization {
                mode: NormalizationMode::Automatic,
                preamp: Decibels::try_from(-3.0)?,
            },
            update_channel: UpdateChannel::Nightly,
            spatial_audio: SpatialAudio::Off,
            history_recording: HistoryRecording::Off,
            sidebar: SidebarMode::Compact,
            contrast: ContrastPreference::Increased,
            now_playing_panel: Some(PanelShare::try_from(0.4)?),
            crossfade: Crossfade::try_from(SIX_SECONDS)?,
        })
    }

    #[test]
    fn settings_saved_before_crossfade_existed_keep_it_off() -> Result<(), Box<dyn Error>> {
        let temporary = TemporaryDatabase::new();
        {
            let mut connection = Connection::open(&temporary.path)?;
            migrate(&mut connection, &MIGRATIONS[..SCHEMA_BEFORE_CROSSFADE])?;
            connection.execute(INSERT_ALBUMS_START_VIEW, [])?;
        }

        let upgraded = Database::open(&temporary.path)?;

        assert_eq!(upgraded.settings()?.crossfade, Crossfade::OFF);
        assert_eq!(upgraded.settings()?.start_view, StartView::Albums);

        Ok(())
    }

    #[test]
    fn settings_saved_before_the_panel_could_be_resized_keep_it_automatic()
    -> Result<(), Box<dyn Error>> {
        let temporary = TemporaryDatabase::new();
        {
            let mut connection = Connection::open(&temporary.path)?;
            migrate(&mut connection, &MIGRATIONS[..SCHEMA_BEFORE_PANEL_SHARE])?;
            connection.execute(INSERT_ALBUMS_START_VIEW, [])?;
        }

        let upgraded = Database::open(&temporary.path)?;

        assert_eq!(upgraded.settings()?.now_playing_panel, None);
        assert_eq!(upgraded.settings()?.start_view, StartView::Albums);

        Ok(())
    }

    #[test]
    fn settings_saved_before_contrast_existed_follow_the_system() -> Result<(), Box<dyn Error>> {
        let temporary = TemporaryDatabase::new();
        {
            let mut connection = Connection::open(&temporary.path)?;
            migrate(&mut connection, &MIGRATIONS[..SCHEMA_BEFORE_CONTRAST])?;
            connection.execute(INSERT_ALBUMS_START_VIEW, [])?;
        }

        let upgraded = Database::open(&temporary.path)?;

        assert_eq!(upgraded.settings()?.contrast, ContrastPreference::System);
        assert_eq!(upgraded.settings()?.start_view, StartView::Albums);

        Ok(())
    }

    #[test]
    fn settings_saved_before_the_sidebar_collapsed_keep_it_expanded() -> Result<(), Box<dyn Error>>
    {
        let temporary = TemporaryDatabase::new();
        {
            let mut connection = Connection::open(&temporary.path)?;
            migrate(&mut connection, &MIGRATIONS[..SCHEMA_BEFORE_SIDEBAR])?;
            connection.execute(INSERT_ALBUMS_START_VIEW, [])?;
        }

        let upgraded = Database::open(&temporary.path)?;

        assert_eq!(upgraded.settings()?.sidebar, SidebarMode::Expanded);
        assert_eq!(upgraded.settings()?.start_view, StartView::Albums);

        Ok(())
    }

    #[test]
    fn settings_saved_before_history_recording_existed_keep_recording() -> Result<(), Box<dyn Error>>
    {
        let temporary = TemporaryDatabase::new();
        {
            let mut connection = Connection::open(&temporary.path)?;
            migrate(
                &mut connection,
                &MIGRATIONS[..SCHEMA_BEFORE_HISTORY_RECORDING],
            )?;
            connection.execute(INSERT_ALBUMS_START_VIEW, [])?;
        }

        let upgraded = Database::open(&temporary.path)?;

        assert_eq!(upgraded.settings()?.history_recording, HistoryRecording::On);
        assert_eq!(upgraded.settings()?.start_view, StartView::Albums);

        Ok(())
    }

    #[test]
    fn settings_saved_before_spatial_audio_existed_load_as_automatic() -> Result<(), Box<dyn Error>>
    {
        let temporary = TemporaryDatabase::new();
        {
            let connection = Connection::open(&temporary.path)?;
            for migration in MIGRATIONS
                .get(..SCHEMA_BEFORE_SPATIAL_AUDIO)
                .unwrap_or_default()
            {
                connection.execute_batch(migration)?;
            }
            connection.pragma_update(
                None,
                "user_version",
                u32::try_from(SCHEMA_BEFORE_SPATIAL_AUDIO)?,
            )?;
            connection.execute(INSERT_ALBUMS_START_VIEW, [])?;
        }

        let upgraded = Database::open(&temporary.path)?;

        assert_eq!(upgraded.settings()?.spatial_audio, SpatialAudio::Automatic);
        assert_eq!(upgraded.settings()?.start_view, StartView::Albums);

        Ok(())
    }

    #[test]
    fn settings_saved_before_update_channels_existed_load_as_stable() -> Result<(), Box<dyn Error>>
    {
        let temporary = TemporaryDatabase::new();
        {
            let connection = Connection::open(&temporary.path)?;
            for migration in MIGRATIONS.get(..SCHEMA_BEFORE_CHANNELS).unwrap_or_default() {
                connection.execute_batch(migration)?;
            }
            connection.pragma_update(
                None,
                "user_version",
                u32::try_from(SCHEMA_BEFORE_CHANNELS)?,
            )?;
            connection.execute(INSERT_ALBUMS_START_VIEW, [])?;
        }

        let upgraded = Database::open(&temporary.path)?;

        assert_eq!(upgraded.settings()?.update_channel, UpdateChannel::Stable);
        assert_eq!(upgraded.settings()?.start_view, StartView::Albums);

        Ok(())
    }

    #[test]
    fn a_fresh_database_holds_the_default_settings() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;

        assert_eq!(database.settings()?, Settings::default());

        Ok(())
    }

    #[test]
    fn saved_settings_survive_reopening_the_database() -> Result<(), Box<dyn Error>> {
        let temporary = TemporaryDatabase::new();
        let saved = customised()?;
        Database::open(&temporary.path)?.save_settings(&saved)?;

        let reopened = Database::open(&temporary.path)?;

        assert_eq!(reopened.settings()?, saved);

        Ok(())
    }

    #[test]
    fn saving_again_replaces_the_previous_settings() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        database.save_settings(&customised()?)?;

        database.save_settings(&Settings::default())?;

        assert_eq!(database.settings()?, Settings::default());

        Ok(())
    }

    #[test]
    fn a_start_view_saved_before_the_home_page_existed_still_loads() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        database.connection.execute(INSERT_ALBUMS_START_VIEW, [])?;

        assert_eq!(database.settings()?.start_view, StartView::Albums);

        Ok(())
    }

    #[test]
    fn rejects_a_stored_theme_it_does_not_know() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        database.connection.execute(INSERT_UNKNOWN_THEME, [])?;

        assert!(matches!(
            database.settings(),
            Err(CacheError::InvalidRow(_))
        ));

        Ok(())
    }

    #[test]
    fn upgrading_turns_a_stored_mica_material_into_blur() -> Result<(), Box<dyn Error>> {
        let temporary = TemporaryDatabase::new();
        {
            let connection = Connection::open(&temporary.path)?;
            for migration in MIGRATIONS.get(..MICA_SCHEMA).unwrap_or_default() {
                connection.execute_batch(migration)?;
            }
            connection.execute(INSERT_ALBUMS_START_VIEW, [])?;
            connection.execute("UPDATE settings SET window_material = 'mica'", [])?;
            connection.pragma_update(None, "user_version", u32::try_from(MICA_SCHEMA)?)?;
        }

        let settings = Database::open(&temporary.path)?.settings()?;

        assert_eq!(settings.window_material, WindowMaterial::Blurred);

        Ok(())
    }

    #[test]
    fn upgrading_from_the_settings_schema_keeps_them_and_stays_opaque() -> Result<(), Box<dyn Error>>
    {
        let temporary = TemporaryDatabase::new();
        {
            let connection = Connection::open(&temporary.path)?;
            connection.execute_batch(CREATE_VERSION_ONE)?;
            connection.execute_batch(CREATE_VERSION_TWO)?;
            connection.execute(INSERT_DARK_VERSION_TWO, [])?;
            connection.pragma_update(None, "user_version", 2)?;
        }

        let settings = Database::open(&temporary.path)?.settings()?;

        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.window_material, WindowMaterial::Opaque);

        Ok(())
    }

    #[test]
    fn upgrading_from_the_window_material_schema_keeps_it_and_uses_the_theme_accent()
    -> Result<(), Box<dyn Error>> {
        let temporary = TemporaryDatabase::new();
        {
            let connection = Connection::open(&temporary.path)?;
            connection.execute_batch(CREATE_VERSION_ONE)?;
            connection.execute_batch(CREATE_VERSION_TWO)?;
            connection.execute_batch(CREATE_VERSION_THREE)?;
            connection.execute(INSERT_DARK_VERSION_TWO, [])?;
            connection.pragma_update(None, "user_version", 3)?;
        }

        let settings = Database::open(&temporary.path)?.settings()?;

        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.accent, AccentColor::Theme);
        assert_eq!(settings.motion, MotionPreference::System);

        Ok(())
    }

    #[test]
    fn upgrading_from_the_motion_schema_keeps_it_and_shows_albums_by_title_in_a_grid()
    -> Result<(), Box<dyn Error>> {
        let temporary = TemporaryDatabase::new();
        {
            let connection = Connection::open(&temporary.path)?;
            for migration in [
                CREATE_VERSION_ONE,
                CREATE_VERSION_TWO,
                CREATE_VERSION_THREE,
                CREATE_VERSION_FOUR,
                CREATE_VERSION_FIVE,
            ] {
                connection.execute_batch(migration)?;
            }
            connection.execute(INSERT_DARK_VERSION_TWO, [])?;
            connection.pragma_update(None, "user_version", 5)?;
        }

        let settings = Database::open(&temporary.path)?.settings()?;

        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.album_sort, AlbumSort::Title);
        assert_eq!(settings.album_layout, AlbumLayout::Grid);

        Ok(())
    }

    #[test]
    fn upgrading_from_the_scrobble_schema_keeps_it_and_streams_the_original_quality()
    -> Result<(), Box<dyn Error>> {
        let temporary = TemporaryDatabase::new();
        {
            let connection = Connection::open(&temporary.path)?;
            for migration in [
                CREATE_VERSION_ONE,
                CREATE_VERSION_TWO,
                CREATE_VERSION_THREE,
                CREATE_VERSION_FOUR,
                CREATE_VERSION_FIVE,
                CREATE_VERSION_SIX,
                CREATE_VERSION_SEVEN,
            ] {
                connection.execute_batch(migration)?;
            }
            connection.execute(INSERT_DARK_VERSION_TWO, [])?;
            connection.pragma_update(None, "user_version", 7)?;
        }

        let settings = Database::open(&temporary.path)?.settings()?;

        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.stream_quality, StreamQuality::Original);

        Ok(())
    }

    #[test]
    fn upgrading_from_the_stream_quality_schema_keeps_it_and_does_not_normalize()
    -> Result<(), Box<dyn Error>> {
        let temporary = TemporaryDatabase::new();
        {
            let connection = Connection::open(&temporary.path)?;
            for migration in [
                CREATE_VERSION_ONE,
                CREATE_VERSION_TWO,
                CREATE_VERSION_THREE,
                CREATE_VERSION_FOUR,
                CREATE_VERSION_FIVE,
                CREATE_VERSION_SIX,
                CREATE_VERSION_SEVEN,
                CREATE_VERSION_EIGHT,
            ] {
                connection.execute_batch(migration)?;
            }
            connection.execute(INSERT_DARK_VERSION_TWO, [])?;
            connection.pragma_update(None, "user_version", 8)?;
        }

        let settings = Database::open(&temporary.path)?.settings()?;

        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.normalization, Normalization::default());

        Ok(())
    }

    #[test]
    fn upgrading_from_the_first_schema_keeps_the_saved_servers() -> Result<(), Box<dyn Error>> {
        let temporary = TemporaryDatabase::new();
        {
            let connection = Connection::open(&temporary.path)?;
            connection.execute_batch(CREATE_VERSION_ONE)?;
            connection.execute(INSERT_SERVER, [])?;
            connection.pragma_update(None, "user_version", 1)?;
        }

        let database = Database::open(&temporary.path)?;

        assert_eq!(database.servers()?.len(), 1);
        assert_eq!(database.settings()?, Settings::default());

        Ok(())
    }
}
