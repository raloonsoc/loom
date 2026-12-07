use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Anchor, AnyElement, AppContext, ClickEvent, Context, ElementId, Hsla, InteractiveElement,
    IntoElement, ParentElement, Pixels, Point, SharedString, StatefulInteractiveElement, Styled,
    Task, TestSupportExt, anchored, deferred, div, px, svg,
};
use loom_audio::Command;
use loom_domain::{OutputDevice, OutputDeviceId};

use super::PlayerBar;
use crate::app_shell::glass::glass_surface;
use crate::assets::IconName;
use crate::theme::palette;

pub(in crate::app_shell) const OUTPUT_BUTTON_ID: &str = "player-output";
pub(in crate::app_shell) const SHEET_OUTPUT_BUTTON_ID: &str = "sheet-output";
pub(in crate::app_shell) const OUTPUT_MENU_ID: &str = "player-output-menu";
pub(in crate::app_shell) const SYSTEM_DEFAULT_ID: &str = "player-output-default";
const OUTPUT_OPTION_PREFIX: &str = "player-output-option";

const MENU_TITLE: &str = "Play on";
const SYSTEM_DEFAULT_LABEL: &str = "System default";
const LOADING_LABEL: &str = "Looking for audio outputs…";
const FAILED_LABEL: &str = "Couldn't list the audio outputs.";

const HOVER_OPACITY: f32 = 0.6;
const MENU_PRIORITY: usize = 3;
const WINDOW_MARGIN: f32 = 8.0;
const MENU_OFFSET_Y: f32 = 10.0;
const MENU_WIDTH: f32 = 260.0;
const MENU_RADIUS: f32 = 12.0;
const MENU_PADDING: f32 = 6.0;
const TITLE_SIZE: f32 = 11.0;
const TITLE_PADDING: f32 = 8.0;
const ROW_HEIGHT: f32 = 32.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_PADDING_X: f32 = 8.0;
const ROW_GAP: f32 = 8.0;
const ROW_TEXT_SIZE: f32 = 13.0;
const CHECK_SIZE: f32 = 14.0;

pub(in crate::app_shell) fn output_option_id(index: usize) -> ElementId {
    (OUTPUT_OPTION_PREFIX, index).into()
}

pub(in crate::app_shell) struct OutputChosen(pub(in crate::app_shell) Option<OutputDeviceId>);

enum Listing {
    Loading,
    Ready(Vec<OutputDevice>),
    Failed,
}

struct OutputMenu {
    position: Point<Pixels>,
    listing: Listing,
}

#[derive(Default)]
pub(super) struct OutputPicker {
    chosen: Option<OutputDeviceId>,
    menu: Option<OutputMenu>,
    listing: Option<Task<()>>,
}

impl PlayerBar {
    pub(in crate::app_shell) fn restore_output_device(&mut self, device: OutputDeviceId) {
        self.output.chosen = Some(device.clone());
        self.send(Command::SetOutputDevice(Some(device)));
    }

    fn open_output_menu(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        self.output.menu = Some(OutputMenu {
            position,
            listing: Listing::Loading,
        });
        let control = Arc::clone(&self.control);
        self.output.listing = Some(cx.spawn(async move |bar, cx| {
            let listed = cx
                .background_spawn(async move { control.output_devices() })
                .await;
            let listing = match listed {
                Ok(devices) => Listing::Ready(devices),
                Err(error) => {
                    tracing::warn!(%error, "could not list the audio outputs");
                    Listing::Failed
                }
            };
            let shown = bar.update(cx, |bar, cx| {
                if let Some(menu) = bar.output.menu.as_mut() {
                    menu.listing = listing;
                    cx.notify();
                }
            });
            if shown.is_err() {
                tracing::debug!("the player closed before the audio outputs were listed");
            }
        }));
        cx.notify();
    }

    fn close_output_menu(&mut self, cx: &mut Context<Self>) {
        if self.output.menu.take().is_some() {
            self.output.listing = None;
            cx.notify();
        }
    }

    fn choose_output(&mut self, device: Option<OutputDeviceId>, cx: &mut Context<Self>) {
        self.close_output_menu(cx);
        if self.output.chosen == device {
            return;
        }
        self.output.chosen.clone_from(&device);
        self.send(Command::SetOutputDevice(device.clone()));
        cx.emit(OutputChosen(device));
    }

    pub(super) fn render_output_button(
        id: &'static str,
        size: f32,
        color: Hsla,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(id)
            .test_support()
            .flex_none()
            .cursor_pointer()
            .hover(|style| style.opacity(HOVER_OPACITY))
            .on_click(cx.listener(|bar, event: &ClickEvent, _, cx| {
                if bar.output.menu.is_some() {
                    bar.close_output_menu(cx);
                    return;
                }
                bar.open_output_menu(event.position(), cx);
            }))
            .child(
                svg()
                    .path(IconName::Speaker.path())
                    .size(px(size))
                    .text_color(color),
            )
    }

    fn render_output_option(
        &self,
        id: ElementId,
        label: SharedString,
        device: Option<OutputDeviceId>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let current = self.output.chosen == device;
        div()
            .id(id)
            .test_support()
            .h(px(ROW_HEIGHT))
            .px(px(ROW_PADDING_X))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(ROW_GAP))
            .rounded(px(ROW_RADIUS))
            .cursor_pointer()
            .text_size(px(ROW_TEXT_SIZE))
            .hover(|row| row.bg(palette(cx).hover_background))
            .on_click(cx.listener(move |bar, _, _, cx| bar.choose_output(device.clone(), cx)))
            .child(div().flex_1().min_w_0().truncate().child(label))
            .when(current, |row| {
                row.child(
                    svg()
                        .path(IconName::Check.path())
                        .size(px(CHECK_SIZE))
                        .flex_none()
                        .text_color(palette(cx).accent),
                )
            })
    }

    fn render_output_status(label: &'static str, cx: &Context<Self>) -> AnyElement {
        div()
            .px(px(ROW_PADDING_X))
            .py(px(TITLE_PADDING))
            .text_size(px(ROW_TEXT_SIZE))
            .text_color(palette(cx).muted_text)
            .child(label)
            .into_any_element()
    }

    pub(super) fn render_output_menu(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let menu = self.output.menu.as_ref()?;
        let default = self
            .render_output_option(
                SYSTEM_DEFAULT_ID.into(),
                SYSTEM_DEFAULT_LABEL.into(),
                None,
                cx,
            )
            .into_any_element();
        let devices: Vec<AnyElement> = match &menu.listing {
            Listing::Loading => vec![Self::render_output_status(LOADING_LABEL, cx)],
            Listing::Failed => vec![Self::render_output_status(FAILED_LABEL, cx)],
            Listing::Ready(devices) => devices
                .iter()
                .enumerate()
                .map(|(index, device)| {
                    self.render_output_option(
                        output_option_id(index),
                        device.name.clone().into(),
                        Some(device.id.clone()),
                        cx,
                    )
                    .into_any_element()
                })
                .collect(),
        };
        let panel = glass_surface(
            div()
                .id(OUTPUT_MENU_ID)
                .test_support()
                .occlude()
                .w(px(MENU_WIDTH))
                .p(px(MENU_PADDING))
                .mb(px(MENU_OFFSET_Y))
                .flex()
                .flex_col()
                .text_color(palette(cx).text)
                .on_mouse_down_out(cx.listener(|bar, _, _, cx| bar.close_output_menu(cx)))
                .child(
                    div()
                        .px(px(ROW_PADDING_X))
                        .py(px(TITLE_PADDING))
                        .text_size(px(TITLE_SIZE))
                        .text_color(palette(cx).muted_text)
                        .child(MENU_TITLE.to_uppercase()),
                )
                .child(default)
                .children(devices),
            MENU_RADIUS,
            cx,
        );
        Some(
            deferred(
                anchored()
                    .position(menu.position)
                    .anchor(Anchor::BottomRight)
                    .snap_to_window_with_margin(px(WINDOW_MARGIN))
                    .child(panel),
            )
            .with_priority(MENU_PRIORITY)
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit as gpui;

    use std::sync::Arc;

    use gpui_kit::{AppContext, TestAppContext};
    use loom_audio::Command;
    use loom_domain::PlaybackEvent;

    use super::{OUTPUT_BUTTON_ID, OUTPUT_MENU_ID, SYSTEM_DEFAULT_ID, output_option_id};
    use crate::app_shell::album_detail::track_id;
    use crate::app_shell::album_grid::card_id;
    use crate::app_shell::player_bar::tests::{FIRST_TRACK, deliver, last_command, player_bar};
    use crate::app_shell::test_support::{
        FakeConnector, MemorySettings, OpenedAlbum, click, open_shell_with, output_device,
        saved_server,
    };
    use crate::settings_store::SettingsStore;
    use loom_domain::{PlaybackState, TrackId};

    const HEADPHONES: usize = 1;

    fn start(cx: &mut TestAppContext, settings: &Arc<MemorySettings>) -> Option<OpenedAlbum> {
        let connector = Arc::new(FakeConnector::default());
        let (window, shell) = open_shell_with(
            cx,
            Arc::clone(&connector),
            settings,
            Some(saved_server().ok()?),
        )
        .ok()?;
        cx.run_until_parked();
        click(cx, window, card_id(0))?;
        let opened = OpenedAlbum {
            window,
            shell,
            connector,
        };
        click(cx, opened.window, track_id(0))?;
        deliver(
            &opened,
            cx,
            vec![
                PlaybackEvent::TrackStarted(TrackId::try_from(FIRST_TRACK).ok()?),
                PlaybackEvent::StateChanged(PlaybackState::Playing),
            ],
        );
        Some(opened)
    }

    fn shows(opened: &OpenedAlbum, cx: &mut TestAppContext, id: gpui_kit::ElementId) -> bool {
        use gpui_kit::test::TestWindowExt;
        cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(id).is_some()
        })
        .unwrap_or_default()
    }

    #[gpui::test]
    fn the_output_button_lists_the_system_default_and_every_device(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = start(cx, &settings);
        assert!(opened.is_some(), "the first track starts");
        let Some(opened) = opened else { return };

        click(cx, opened.window, OUTPUT_BUTTON_ID);

        assert!(shows(&opened, cx, OUTPUT_MENU_ID.into()));
        assert!(shows(&opened, cx, SYSTEM_DEFAULT_ID.into()));
        assert!(shows(&opened, cx, output_option_id(0)));
        assert!(shows(&opened, cx, output_option_id(HEADPHONES)));
    }

    #[gpui::test]
    fn choosing_a_device_switches_playback_and_remembers_it(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = start(cx, &settings);
        assert!(opened.is_some(), "the first track starts");
        let Some(opened) = opened else { return };
        let headphones = output_device(HEADPHONES).map(|device| device.id);

        click(cx, opened.window, OUTPUT_BUTTON_ID);
        click(cx, opened.window, output_option_id(HEADPHONES));

        assert_eq!(
            last_command(&opened),
            Some(Command::SetOutputDevice(headphones.clone()))
        );
        assert_eq!(settings.saved_output_device(), headphones);
        assert!(!shows(&opened, cx, OUTPUT_MENU_ID.into()));

        click(cx, opened.window, OUTPUT_BUTTON_ID);
        click(cx, opened.window, SYSTEM_DEFAULT_ID);

        assert_eq!(last_command(&opened), Some(Command::SetOutputDevice(None)));
        assert_eq!(settings.saved_output_device(), None);
    }

    #[gpui::test]
    fn the_remembered_device_is_used_when_the_library_opens(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let headphones = output_device(HEADPHONES).map(|device| device.id);
        assert!(
            settings.save_output_device(headphones.as_ref()).is_ok(),
            "the memory store accepts the device"
        );

        let opened = start(cx, &settings);
        assert!(opened.is_some(), "the first track starts");
        let Some(opened) = opened else { return };

        assert!(
            opened
                .connector
                .player
                .commands()
                .contains(&Command::SetOutputDevice(headphones))
        );
        assert!(player_bar(&opened, cx).is_some());
    }
}
