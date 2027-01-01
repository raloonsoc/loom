use std::cell::Cell;
use std::sync::Arc;

use loom_cache::CoverArtStore;
use loom_domain::{OutputDeviceId, Server, Settings, WindowMaterial};
use rune::raw_window_handle::WindowHandle as RawWindowHandle;
use rune::{App, AppSpec, BlurPolicy, CloseResponse, Cx, El, Tx, WindowHandle, col};
use thiserror::Error;

use crate::app_menu::settings_item;
use crate::background::{Background, Change, Executor, Task, ThreadExecutor};
use crate::cover_cache::on_screen;
use crate::keymap::{
    APP_SHELL_CONTEXT, OpenCommandPalette, OpenSettings, Quit, RefreshLibrary, ShowAlbums,
    ShowArtists, ToggleSidebar, keymap,
};
use crate::theme::{FONT_FAMILIES, FONTS};
use crate::window_material;
use media_bridge::MediaBridge;
use title_bar::{TITLE_BAR_HEIGHT, window_frame::WindowFrame};
use window_close::Closing;

pub use media_bridge::MediaSource;

mod action_menu;
mod album_page;
#[cfg(test)]
mod captures;
mod chrome;
pub use album_tile::{AlbumSubtitle, Tile, TileShape, TileStyle, render_cover, tile_width};

mod album_tile;
mod albums;
mod ambience;
mod annotation_sync;
mod artist_grid;
mod artist_links;
mod artist_page;
mod artist_songs;

mod command_palette;
mod connect;
mod cover_flight;
#[cfg(test)]
mod cover_flight_tests;
mod cover_marks;
mod cover_thumb;
mod favorites;
#[cfg(test)]
mod floating_chrome_tests;
mod folder_view;
#[cfg(test)]
mod frame_cost;
#[cfg(test)]
mod help_tests;
mod immersive;
mod instant_mix;
mod known_pages;
mod library;
mod library_refresh;
mod library_scan;
mod media_bridge;
mod music_folders;
mod navigation;
mod notice;
mod output_device;
mod page_header;
mod page_heading;
mod page_picture;
mod page_scroll;
mod player_bar;
mod playlist_mosaic;
mod playlist_page;
mod playlist_shelf;
mod playlists;
mod podcast_view;
#[cfg(test)]
mod press_tests;
mod radio_view;
mod row_drag;
mod saves;
mod screen;
mod scrobble_sync;
#[cfg(test)]
mod scroll_fade_tests;
mod settings;
mod shares;
mod sidebar;
mod sort_menu;
#[cfg(test)]
mod sticky_disc_tests;
#[cfg(test)]
pub(crate) mod test_support;
mod title_bar;
mod track_table;
mod update_pill;
#[cfg(test)]
mod wait_times;
mod window_close;

pub use action_menu::{MenuTarget, PlaylistEntry};
pub use album_page::AlbumPage;
pub use artist_page::ArtistPage;
pub use connect::{ConnectFailure, ConnectForm, ConnectStatus};
pub use instant_mix::MixSeed;
pub use library::{
    AlbumFilter, AlbumList, AlbumLoad, Browser, FilteredPage, LibraryExtras, PageId, ViewPage,
};
pub use library_refresh::LIBRARY_REFRESH_INTERVAL;
pub use library_scan::{LibraryScan, SCAN_POLL_INTERVAL};
pub use music_folders::MusicFolders;
pub use notice::Notice;
pub use page_scroll::PageScroll;
pub use playlist_page::PlaylistPage;
pub use screen::{LibraryContent, Page, Screen};
pub use settings::SettingsSection;
pub use sidebar::LibraryView;
pub use title_bar::Breadcrumb;
pub use track_table::{RowEditing, TableEdit, TrackListing, TrackTable};

const APP_NAME: &str = "Loom";
pub(crate) const INITIAL_SIZE: (f32, f32) = (1280.0, 800.0);
const SHELL_KEY: &str = "app-shell";
const CONTENT_KEY: &str = "app-content";
const TITLE_BAR_ORDER: i16 = 1;
const RESUME_TASK: &str = "loom-resume-server";

#[derive(Debug, PartialEq, Eq, Error)]
pub enum NativeWindowError {
    #[error("window is not open")]
    NotOpen,
    #[error("window handle unavailable: {0}")]
    HandleUnavailable(String),
}

pub struct Startup {
    pub saved_server: Option<Server>,
    pub settings: Settings,
    pub output_device: Option<OutputDeviceId>,
    pub updater: Option<Arc<dyn crate::Updater>>,
    pub media: Option<MediaSource>,
}

pub struct Shell {
    ambience: ambience::Ambience,
    background: Background<Shell>,
    sort_menu: Option<sort_menu::SortMenu>,
    connector: Arc<dyn crate::ServerConnector>,
    settings_store: Arc<dyn crate::SettingsStore>,
    pub settings: Settings,
    pub screen: Screen,
    settings_scroll: PageScroll,
    settings_ui: settings::SettingsUi,
    pub notice: Option<Notice>,
    pub output_device: Option<OutputDeviceId>,
    saves: saves::Saves,
    closing: Closing,
    close_timeout: Option<Task>,
    self_updates: Option<update_pill::SelfUpdates>,
    window: Option<WindowHandle>,
    action_menu: Option<action_menu::OpenMenu>,
    row_drop_hover: Option<(&'static str, usize)>,
    custom_covers: Option<crate::CustomCovers<Shell>>,
    motion_reduced: Cell<bool>,
    narrow_window: sidebar::rail::NarrowWindow,
    media: Option<MediaBridge>,
    artwork: Option<Arc<CoverArtStore>>,
    native_media: media_bridge::NativeMedia,
}

#[must_use]
pub fn app(
    startup: Startup,
    connector: Arc<dyn crate::ServerConnector>,
    settings_store: Arc<dyn crate::SettingsStore>,
) -> App<Shell> {
    app_with_executor(startup, connector, settings_store, Arc::new(ThreadExecutor))
}

#[must_use]
pub(crate) fn app_with_executor(
    startup: Startup,
    connector: Arc<dyn crate::ServerConnector>,
    settings_store: Arc<dyn crate::SettingsStore>,
    executor: Arc<dyn Executor>,
) -> App<Shell> {
    app_with_view(startup, connector, settings_store, executor, view)
}

fn app_with_view(
    startup: Startup,
    connector: Arc<dyn crate::ServerConnector>,
    settings_store: Arc<dyn crate::SettingsStore>,
    executor: Arc<dyn Executor>,
    render: fn(&Shell, &mut Cx<Shell>) -> El,
) -> App<Shell> {
    let material = window_material::usable_material(startup.settings.window_material);
    let app = App::new(AppSpec {
        #[cfg(test)]
        scenes: captures::SCENES,
        fonts: FONTS,
        families: FONT_FAMILIES,
        poll: Some(poll),
        ..AppSpec::without_init(APP_NAME, INITIAL_SIZE, render)
    })
    .blur_policy(BlurPolicy::Auto)
    .image_gpu_budget(on_screen::budget());
    let background_handle = app.handle();
    let saves_handle = app.handle();
    let window_handle = app.handle();
    let released_handle = app.handle();
    let saves_executor = Arc::clone(&executor);
    let native_media = media_bridge::NativeMedia::default();
    let released_media = native_media.clone();
    app.init(move || {
        let background = Background::new(background_handle, executor);
        let saves = saves::Saves::new(saves_handle, saves_executor);
        let Startup {
            saved_server,
            settings,
            output_device,
            updater,
            media,
        } = startup;
        let screen = match &saved_server {
            Some(server) => Screen::Library {
                server: server.clone(),
                page: Page::from(settings.start_view),
                content: LibraryContent::Connecting,
            },
            None => Screen::Connect(Box::default()),
        };
        let (prepared_media, artwork) = match media {
            Some(MediaSource::Prepared(system)) => (Some(system), None),
            Some(MediaSource::Native(artwork)) => (None, Some(artwork)),
            None => (None, None),
        };
        let mut shell = Shell {
            ambience: ambience::Ambience::new(background.clone()),
            background,
            sort_menu: None,
            connector,
            settings_store,
            settings,
            screen,
            settings_scroll: settings::section_scroll(SettingsSection::default()),
            settings_ui: settings::SettingsUi::new(settings),
            notice: None,
            output_device,
            saves,
            closing: Closing::Open,
            close_timeout: None,
            self_updates: updater.map(update_pill::SelfUpdates::new),
            window: None,
            action_menu: None,
            row_drop_hover: None,
            custom_covers: None,
            motion_reduced: Cell::new(false),
            narrow_window: sidebar::rail::NarrowWindow::default(),
            media: None,
            artwork,
            native_media,
        };
        if let Some(media) = prepared_media {
            shell.install_media(media);
        }
        if let Some(server) = saved_server {
            shell.resume_saved_server(server);
        }
        shell.check_for_updates();
        shell
    })
    .srgb_blend(true)
    .centered()
    .transparent(window_material::transparent(material))
    .window_backdrop(window_material::backdrop(material))
    .titlebar(title_bar::titlebar())
    .on_window(move |window| {
        let window = window.clone();
        window_handle.update(move |shell, _| shell.attach_window(window));
    })
    .on_window_released(move |_| {
        released_media.release();
        released_handle.update(|shell, _| shell.release_window());
    })
    .on_close(|shell, _| shell.release_window())
    .on_close_request(window_close::on_close_request)
    .on_quit_request_with_reason(window_close::on_quit_request)
    .on_quit(window_close::on_quit)
    .menu_item(settings_item())
    .keymap(keymap())
}

impl Shell {
    pub fn set_material(&mut self, material: WindowMaterial, tx: &mut Tx) {
        if self.settings.window_material == material {
            return;
        }
        self.change_settings(|settings| settings.window_material = material);
        window_material::apply(window_material::usable_material(material), tx);
    }

    pub(super) fn resume_saved_server(&mut self, server: Server) {
        let connector = Arc::clone(&self.connector);
        let sort = self.settings.album_sort;
        match self.background.run(
            RESUME_TASK,
            move || {
                let folder = server.music_folder.clone();
                let mut session = connector.resume(server)?;
                session.copy = session.kept.load(folder, sort);
                Ok(session)
            },
            Shell::finish_resume,
        ) {
            Ok(task) => task.detach(),
            Err(error) => {
                tracing::warn!(%error, "could not start connecting to the saved server");
                if let Screen::Library { content, .. } = &mut self.screen
                    && matches!(content, LibraryContent::Connecting)
                {
                    *content = LibraryContent::Failed(crate::ConnectError::Unreachable);
                }
            }
        }
    }

    fn finish_resume(
        &mut self,
        result: Result<crate::Session, crate::ConnectError>,
        tx: &mut Tx,
    ) -> Change {
        let Screen::Library { page, content, .. } = &self.screen else {
            return Change::Silent;
        };
        if !matches!(content, LibraryContent::Connecting) {
            return Change::Silent;
        }
        let page = *page;
        match result {
            Ok(session) => {
                let now = tx.wall_time();
                library::open_session(self, session, page, now);
                Change::Visible
            }
            Err(error) => {
                if let Screen::Library { content, .. } = &mut self.screen {
                    *content = LibraryContent::Failed(error);
                }
                Change::Visible
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn screen_page(&self) -> Option<Page> {
        match &self.screen {
            Screen::Library { page, .. } => Some(*page),
            Screen::Connect(_) => None,
        }
    }

    /// # Errors
    ///
    /// Returns an error when the native window is not open or its raw handle is unavailable.
    pub fn with_native_window<R>(
        &self,
        f: impl for<'a> FnOnce(RawWindowHandle<'a>) -> R,
    ) -> Result<R, NativeWindowError> {
        let Some(window) = &self.window else {
            return Err(NativeWindowError::NotOpen);
        };
        window
            .with_raw_handle(f)
            .map_err(NativeWindowError::HandleUnavailable)
    }
}

fn poll(shell: &mut Shell, clock: f64, tx: &mut Tx) -> bool {
    shell.sweep_lyrics(clock, tx);
    false
}

fn view(shell: &Shell, cx: &mut Cx<Shell>) -> El {
    view_on(shell, cx, WindowFrame::current())
}

fn view_on(shell: &Shell, cx: &mut Cx<Shell>, frame: WindowFrame) -> El {
    #[cfg(test)]
    test_support::record_view();
    let plain = shell.theme_for(cx);
    window_material::apply_dark(shell, plain.appearance.is_dark());
    let reduced = shell.reduces_motion(cx.system_reduced_motion());
    shell.motion_reduced.set(reduced);
    shell.fit_sidebar(cx.window_width());
    let themes = shell.ambience.dress(shell, &plain, reduced);
    let theme = themes.window;
    let scale = cx.env().scale;
    cx.foreground(theme.palette.text.into());
    cx.reduced_motion(reduced);
    let window_active = cx.window_focused();
    let now = cx.wall_time();
    let immersion = immersive::update(
        shell,
        cx,
        window_active,
        reduced,
        theme.palette.contrast,
        now,
    );

    let mut root = col()
        .key(SHELL_KEY)
        .key_context(APP_SHELL_CONTEXT)
        .w_full()
        .h_full()
        .fill(shell.ambience.ground(&theme).into());
    root = shell_keys(root);
    root = root
        .children(window_material::layer(theme.material))
        .children(shell.ambience.layers(&theme, immersion, cx.window_size()))
        .children(immersive::render_backdrop(shell, cx, &plain, immersion));
    let content = match &shell.screen {
        Screen::Connect(_) => col()
            .w_full()
            .h_full()
            .pt(TITLE_BAR_HEIGHT)
            .child(connect::render(shell, &theme, scale)),
        Screen::Library { .. } => {
            library::render(shell, cx, &plain, &themes, scale, immersion, frame)
        }
    };
    root = root
        .child(
            title_bar::render(shell, cx, &theme, scale, immersion, frame)
                .paint_order(TITLE_BAR_ORDER),
        )
        .child(
            col()
                .key(CONTENT_KEY)
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .child(content),
        );
    root = root.children(shell.render_playback_output_menu(&theme, scale));
    root = root.children(sort_menu::menu(shell, &theme, scale));
    if let Some(notice) = &shell.notice {
        root = root.child(notice::render(notice, &theme, scale));
    }
    root = root.children(action_menu::render(shell, cx, &theme));
    root.children(command_palette::render(shell, &theme))
}

fn shell_keys(element: El) -> El {
    player_bar::on_playback_keys(
        element
            .on_action::<Shell, Quit>(on_quit)
            .on_action::<Shell, OpenSettings>(on_open_settings)
            .on_action::<Shell, OpenCommandPalette>(command_palette::on_open_command_palette)
            .on_action::<Shell, ShowAlbums>(on_show_albums)
            .on_action::<Shell, ShowArtists>(on_show_artists)
            .on_action::<Shell, ToggleSidebar>(on_toggle_sidebar)
            .on_action::<Shell, RefreshLibrary>(on_refresh_library),
    )
}

fn on_quit(shell: &mut Shell, tx: &mut Tx) -> bool {
    if shell.close_requested() == CloseResponse::Close {
        tx.quit();
    }
    true
}

fn on_open_settings(shell: &mut Shell, tx: &mut Tx) -> bool {
    shell.open_settings(SettingsSection::default(), tx);
    true
}

fn on_show_albums(shell: &mut Shell, tx: &mut Tx) -> bool {
    shell.show_view(LibraryView::Albums, tx);
    true
}

fn on_show_artists(shell: &mut Shell, tx: &mut Tx) -> bool {
    shell.show_view(LibraryView::Artists, tx);
    true
}

fn on_toggle_sidebar(shell: &mut Shell, tx: &mut Tx) -> bool {
    shell.toggle_sidebar(tx);
    true
}

fn on_refresh_library(shell: &mut Shell, tx: &mut Tx) -> bool {
    shell.refresh_library_at(tx.wall_time());
    true
}

#[cfg(test)]
mod tests {
    use super::test_support::runtime;
    use super::{INITIAL_SIZE, NativeWindowError, SHELL_KEY};

    #[test]
    fn the_shell_fills_the_window() {
        let mut runtime = runtime();
        runtime.frame(0.0);
        assert_eq!(
            runtime.presented(SHELL_KEY).map(|(rect, _)| rect),
            Some([0.0, 0.0, INITIAL_SIZE.0, INITIAL_SIZE.1]),
        );
    }

    #[test]
    fn native_window_access_is_unavailable_before_the_window_opens() {
        let mut runtime = runtime();
        runtime.frame(0.0);
        assert!(matches!(
            runtime.state.with_native_window(|_| ()),
            Err(NativeWindowError::NotOpen)
        ));
    }
}
