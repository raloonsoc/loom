mod action_menu;
mod album_detail;
mod album_filter;
mod album_grid;
mod album_layout;
mod album_tile;
mod annotation_sync;
mod artist_grid;
mod artist_links;
mod artist_page;
mod browse_list;
mod command_palette;
mod connect_server;
mod cover_cache;
mod custom_covers;
mod entrance;
mod favorites;
mod folder_view;
mod glass;
mod header_button;
mod home;
mod hover_ease;
mod immersive;
mod instant_mix;
mod library;
mod library_extras;
mod library_refresh;
mod library_scan;
mod line_slider;
mod media_bridge;
mod menu_requests;
mod music_folders;
mod navigation;
mod notice;
mod output_device;
mod page_section;
mod page_transition;
mod playback_keys;
mod player_bar;
mod playing_mark;
mod playlist_page;
mod playlist_shelf;
mod playlists;
mod podcast_view;
mod radio_view;
mod rating_stars;
mod scrobble_sync;
mod settings;
mod shares;
mod sidebar;
#[cfg(test)]
mod test_support;
mod title_bar;
mod track_table;
mod update_bar;
mod window_close;

use std::sync::Arc;

use gpui_kit::{
    AnyElement, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Render, Styled, Subscription, Window, WindowAppearance, div,
};
use loom_domain::{OutputDeviceId, Server, Settings, StartView};

use crate::UI_FONT_FAMILY;
use crate::keymap::{
    APP_SHELL_CONTEXT, CloseWindow, OpenCommandPalette, OpenSettings, Quit, RefreshLibrary,
    ShowAlbums, ShowArtists,
};
use crate::server_connector::{ServerConnector, Session};
use crate::settings_store::SettingsStore;
use crate::system_media::SystemMedia;
use crate::theme::palette;
use crate::updater::Updater;
use connect_server::ConnectForm;
use library::LibraryContent;
use media_bridge::MediaBridge;
use notice::Notice;
use output_device::OutputChoice;
use settings::{SettingsControls, SettingsSection, apply_look};
use sidebar::LibraryView;
pub use title_bar::shell_window_options;
use update_bar::SelfUpdates;
use window_close::Closing;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Startup {
    pub saved_server: Option<Server>,
    pub settings: Settings,
    pub output_device: Option<OutputDeviceId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Library(LibraryView),
    Settings(SettingsSection),
}

impl From<StartView> for Page {
    fn from(view: StartView) -> Self {
        Self::Library(match view {
            StartView::Home => LibraryView::Home,
            StartView::Albums => LibraryView::Albums,
            StartView::Artists => LibraryView::Artists,
        })
    }
}

enum Screen {
    Connect(ConnectForm),
    Library {
        server: Server,
        page: Page,
        content: LibraryContent,
    },
}

pub struct AppShell {
    connector: Arc<dyn ServerConnector>,
    settings_store: Arc<dyn SettingsStore>,
    settings: Settings,
    system_appearance: WindowAppearance,
    controls: SettingsControls,
    screen: Screen,
    media: Entity<MediaBridge>,
    focus_handle: FocusHandle,
    closing: Closing,
    notice: Option<Notice>,
    output: OutputChoice,
    self_updates: Option<SelfUpdates>,
    _appearance: Subscription,
}

impl AppShell {
    #[must_use]
    pub fn new(
        connector: Arc<dyn ServerConnector>,
        settings_store: Arc<dyn SettingsStore>,
        startup: Startup,
        media: SystemMedia,
        updater: Option<Arc<dyn Updater>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Startup {
            saved_server,
            settings,
            output_device,
        } = startup;
        let system_appearance = window.appearance();
        apply_look(settings, system_appearance, window, cx);
        let appearance = cx.observe_window_appearance(window, |shell, window, cx| {
            shell.system_appearance = window.appearance();
            apply_look(shell.settings, shell.system_appearance, window, cx);
        });
        let media = cx.new(|cx| MediaBridge::new(media, cx));
        Self::guard_window_close(window, cx);
        let focus_handle = cx.focus_handle();
        let screen = match saved_server {
            Some(server) => {
                focus_handle.focus(window, cx);
                Self::resume(Arc::clone(&connector), server.clone(), window, cx);
                Screen::Library {
                    server,
                    page: settings.start_view.into(),
                    content: LibraryContent::Connecting,
                }
            }
            None => Screen::Connect(ConnectForm::new(window, cx)),
        };
        let self_updates = updater.map(|updater| Self::start_update_checks(updater, cx));

        Self {
            connector,
            settings_store,
            controls: SettingsControls::new(settings, window, cx),
            settings,
            system_appearance,
            screen,
            media,
            focus_handle,
            closing: Closing::default(),
            notice: None,
            output: OutputChoice::new(output_device),
            self_updates,
            _appearance: appearance,
        }
    }

    fn open_session(&mut self, session: Session, window: &mut Window, cx: &mut Context<Self>) {
        let server = session.server.clone();
        let content = LibraryContent::ready(
            session,
            (self.settings, Arc::clone(&self.settings_store)),
            &self.media.clone(),
            window,
            cx,
        );
        self.screen = Screen::Library {
            server,
            page: self.settings.start_view.into(),
            content,
        };
        self.load_home_if_shown(cx);
        self.restore_output_device(cx);
        self.focus_handle.focus(window, cx);
        cx.notify();
    }
}

impl Render for AppShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let immersion = self.immersion(window.is_window_active(), cx);
        if immersion.moving {
            window.request_animation_frame();
        }
        let backdrop = self.window_backdrop(immersion, cx);
        let content: AnyElement = match &self.screen {
            Screen::Connect(form) => Self::render_connect(form, cx).into_any_element(),
            Screen::Library {
                server,
                page,
                content,
            } => self
                .render_library(server, *page, content, immersion, cx)
                .into_any_element(),
        };

        playback_keys::on_playback_keys(
            div()
                .key_context(APP_SHELL_CONTEXT)
                .track_focus(&self.focus_handle),
            cx,
        )
        .on_action(cx.listener(|shell, _: &ShowAlbums, _, cx| {
            shell.show_view(LibraryView::Albums, cx);
        }))
        .on_action(cx.listener(|shell, _: &ShowArtists, _, cx| {
            shell.show_view(LibraryView::Artists, cx);
        }))
        .on_action(cx.listener(|shell, _: &OpenCommandPalette, window, cx| {
            shell.open_command_palette(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &RefreshLibrary, _, cx| {
            shell.refresh_library(cx);
        }))
        .on_action(cx.listener(|shell, _: &CloseWindow, window, cx| {
            shell.close_and_remove_window(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &Quit, window, cx| {
            shell.close_and_remove_window(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &OpenSettings, _, cx| {
            shell.open_settings(SettingsSection::default(), cx);
        }))
        .font_family(UI_FONT_FAMILY)
        .relative()
        .size_full()
        .bg(palette(cx).page_background)
        .text_color(palette(cx).text)
        .flex()
        .flex_col()
        .children(backdrop)
        .child(self.render_title_bar(window, immersion, cx))
        .children(self.render_update_bar(cx))
        .child(div().flex_1().min_h_0().child(content))
        .children(self.action_menu())
        .children(self.command_palette())
        .children(self.render_notice(cx))
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit as gpui;
    use std::sync::Arc;

    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, TestAppContext};

    use super::test_support::open_shell;

    #[gpui::test]
    fn opens_a_window_with_the_app_shell(cx: &mut TestAppContext) {
        let rendered = open_shell(cx, Arc::default(), None).and_then(|(window, _shell)| {
            cx.update_window(window, |_, window, cx| window.render_frame(cx))
        });

        assert!(
            rendered.is_ok(),
            "the app shell opens and renders in a window"
        );
    }
}
