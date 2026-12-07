use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Anchor, AnyElement, AppContext, ClickEvent, Context, ElementId, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Pixels, Point, SharedString, StatefulInteractiveElement, Styled,
    Task, TestSupportExt, anchored, deferred, div, px, svg,
};
use loom_audio::Command;
use loom_domain::{OutputConnection, OutputDevice, OutputDeviceId, OutputDevices, OutputKind};

use super::PlayerBar;
use crate::app_shell::glass::glass_surface;
use crate::assets::IconName;
use crate::theme::palette;

pub(in crate::app_shell) const OUTPUT_CHIP_ID: &str = "now-playing-output";
pub(in crate::app_shell) const OUTPUT_MENU_ID: &str = "now-playing-output-menu";
const OUTPUT_OPTION_PREFIX: &str = "now-playing-output-option";

const SYSTEM_DEFAULT_LABEL: &str = "System default";
const LOADING_LABEL: &str = "Looking for audio outputs…";
const FAILED_LABEL: &str = "Couldn't list the audio outputs.";

const MENU_PRIORITY: usize = 3;
const WINDOW_MARGIN: f32 = 8.0;
const MENU_OFFSET_Y: f32 = 12.0;
const MENU_GAP: f32 = 8.0;
const CHIP_HEIGHT: f32 = 26.0;
const CHIP_MAX_WIDTH: f32 = 180.0;
const CHIP_PADDING_X: f32 = 10.0;
const CHIP_GAP: f32 = 6.0;
const CHIP_TEXT_SIZE: f32 = 12.0;
const CHIP_ICON_SIZE: f32 = 13.0;
const OPTION_HEIGHT: f32 = 36.0;
const OPTION_MAX_WIDTH: f32 = 280.0;
const OPTION_RADIUS: f32 = 10.0;
const OPTION_PADDING_X: f32 = 12.0;
const OPTION_GAP: f32 = 8.0;
const OPTION_TEXT_SIZE: f32 = 13.0;
const OPTION_ICON_SIZE: f32 = 15.0;
const TAG_SIZE: f32 = 9.0;
const HOVER_OPACITY: f32 = 0.75;

pub(in crate::app_shell) fn output_option_id(index: usize) -> ElementId {
    (OUTPUT_OPTION_PREFIX, index).into()
}

fn kind_icon(kind: OutputKind) -> IconName {
    match kind {
        OutputKind::Computer => IconName::Laptop,
        OutputKind::Headphones => IconName::Headphones,
        OutputKind::Display => IconName::Monitor,
        OutputKind::Speakers => IconName::Speaker,
    }
}

fn connection_tag(connection: OutputConnection) -> Option<&'static str> {
    match connection {
        OutputConnection::Usb => Some("USB"),
        OutputConnection::Bluetooth => Some("BT"),
        OutputConnection::Hdmi => Some("HDMI"),
        OutputConnection::DisplayPort => Some("DP"),
        OutputConnection::Digital => Some("S/PDIF"),
        OutputConnection::Network => Some("NET"),
        OutputConnection::BuiltIn | OutputConnection::Other => None,
    }
}

pub(in crate::app_shell) struct OutputChosen(pub(in crate::app_shell) Option<OutputDeviceId>);

#[derive(Default)]
enum Listing {
    #[default]
    Unknown,
    Ready(OutputDevices),
    Failed,
}

#[derive(Default)]
pub(super) struct OutputPicker {
    chosen: Option<OutputDeviceId>,
    listing: Listing,
    menu: Option<Point<Pixels>>,
    refreshing: Option<Task<()>>,
}

impl PlayerBar {
    pub(in crate::app_shell) fn restore_output_device(&mut self, device: OutputDeviceId) {
        self.output.chosen = Some(device.clone());
        self.send(Command::SetOutputDevice(Some(device)));
    }

    pub(super) fn refresh_outputs(&mut self, cx: &mut Context<Self>) {
        let control = Arc::clone(&self.control);
        self.output.refreshing = Some(cx.spawn(async move |bar, cx| {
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
                bar.output.listing = listing;
                cx.notify();
            });
            if shown.is_err() {
                tracing::debug!("the player closed before the audio outputs were listed");
            }
        }));
    }

    fn playing_output(&self) -> Option<&OutputDevice> {
        match &self.output.listing {
            Listing::Ready(devices) => devices.playing(self.output.chosen.as_ref()),
            Listing::Unknown | Listing::Failed => None,
        }
    }

    pub(in crate::app_shell) fn output_label(&self) -> SharedString {
        self.playing_output()
            .map_or(SYSTEM_DEFAULT_LABEL.into(), |device| {
                device.name.clone().into()
            })
    }

    fn open_output_menu(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        self.output.menu = Some(position);
        self.refresh_outputs(cx);
        cx.notify();
    }

    pub(super) fn close_output_menu(&mut self, cx: &mut Context<Self>) {
        if self.output.menu.take().is_some() {
            cx.notify();
        }
    }

    fn choose_output(&mut self, device: OutputDeviceId, cx: &mut Context<Self>) {
        self.close_output_menu(cx);
        if self.playing_output().map(|playing| &playing.id) == Some(&device) {
            return;
        }
        self.output.chosen = Some(device.clone());
        self.send(Command::SetOutputDevice(Some(device.clone())));
        cx.emit(OutputChosen(Some(device)));
    }

    pub(super) fn render_output_chip(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let icon = self
            .playing_output()
            .map_or(IconName::Speaker, |device| kind_icon(device.kind));
        let hover = palette(cx).hover_background;
        div()
            .id(OUTPUT_CHIP_ID)
            .test_support()
            .flex_none()
            .max_w(px(CHIP_MAX_WIDTH))
            .h(px(CHIP_HEIGHT))
            .px(px(CHIP_PADDING_X))
            .flex()
            .items_center()
            .gap(px(CHIP_GAP))
            .rounded_full()
            .bg(palette(cx).icon_surface)
            .text_size(px(CHIP_TEXT_SIZE))
            .text_color(palette(cx).text)
            .cursor_pointer()
            .hover(move |chip| chip.bg(hover))
            .on_click(cx.listener(|bar, event: &ClickEvent, _, cx| {
                if bar.output.menu.is_some() {
                    bar.close_output_menu(cx);
                    return;
                }
                bar.open_output_menu(event.position(), cx);
            }))
            .child(
                svg()
                    .path(icon.path())
                    .size(px(CHIP_ICON_SIZE))
                    .flex_none()
                    .text_color(palette(cx).muted_text),
            )
            .child(div().min_w_0().truncate().child(self.output_label()))
    }

    fn render_output_option(
        &self,
        index: usize,
        device: &OutputDevice,
        cx: &Context<Self>,
    ) -> AnyElement {
        let current = self.playing_output().map(|playing| &playing.id) == Some(&device.id);
        let id = device.id.clone();
        let tone = if current {
            palette(cx).text
        } else {
            palette(cx).muted_text
        };
        glass_surface(
            div()
                .id(output_option_id(index))
                .test_support()
                .max_w(px(OPTION_MAX_WIDTH))
                .h(px(OPTION_HEIGHT))
                .px(px(OPTION_PADDING_X))
                .flex()
                .items_center()
                .gap(px(OPTION_GAP))
                .text_size(px(OPTION_TEXT_SIZE))
                .text_color(tone)
                .cursor_pointer()
                .hover(|option| option.opacity(HOVER_OPACITY))
                .on_click(cx.listener(move |bar, _, _, cx| bar.choose_output(id.clone(), cx)))
                .child(
                    svg()
                        .path(kind_icon(device.kind).path())
                        .size(px(OPTION_ICON_SIZE))
                        .flex_none()
                        .text_color(tone),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .when(current, |name| name.font_weight(FontWeight::MEDIUM))
                        .child(SharedString::from(device.name.clone())),
                )
                .children(connection_tag(device.connection).map(|tag| {
                    div()
                        .flex_none()
                        .text_size(px(TAG_SIZE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette(cx).muted_text)
                        .child(tag)
                }))
                .when(current, |option| {
                    option.child(
                        svg()
                            .path(IconName::Check.path())
                            .size(px(OPTION_ICON_SIZE))
                            .flex_none()
                            .text_color(palette(cx).accent),
                    )
                }),
            OPTION_RADIUS,
            cx,
        )
        .into_any_element()
    }

    fn render_output_status(label: &'static str, cx: &Context<Self>) -> AnyElement {
        glass_surface(
            div()
                .h(px(OPTION_HEIGHT))
                .px(px(OPTION_PADDING_X))
                .flex()
                .items_center()
                .text_size(px(OPTION_TEXT_SIZE))
                .text_color(palette(cx).muted_text)
                .child(label),
            OPTION_RADIUS,
            cx,
        )
        .into_any_element()
    }

    pub(super) fn render_output_menu(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let position = self.output.menu?;
        let options: Vec<AnyElement> = match &self.output.listing {
            Listing::Unknown => vec![Self::render_output_status(LOADING_LABEL, cx)],
            Listing::Failed => vec![Self::render_output_status(FAILED_LABEL, cx)],
            Listing::Ready(listed) => listed
                .devices
                .iter()
                .enumerate()
                .map(|(index, device)| self.render_output_option(index, device, cx))
                .collect(),
        };
        let stack = div()
            .id(OUTPUT_MENU_ID)
            .test_support()
            .occlude()
            .mb(px(MENU_OFFSET_Y))
            .flex()
            .flex_col()
            .items_end()
            .gap(px(MENU_GAP))
            .on_mouse_down_out(cx.listener(|bar, _, _, cx| bar.close_output_menu(cx)))
            .children(options);
        Some(
            deferred(
                anchored()
                    .position(position)
                    .anchor(Anchor::BottomRight)
                    .snap_to_window_with_margin(px(WINDOW_MARGIN))
                    .child(stack),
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

    use gpui_kit::{AppContext, SharedString, TestAppContext};
    use loom_audio::Command;
    use loom_domain::{PlaybackEvent, PlaybackState, TrackId};

    use super::{OUTPUT_CHIP_ID, OUTPUT_MENU_ID, output_option_id};
    use crate::app_shell::album_detail::track_id;
    use crate::app_shell::album_grid::card_id;
    use crate::app_shell::player_bar::EXPAND_ID;
    use crate::app_shell::player_bar::sheet::SHEET_SLIDE;
    use crate::app_shell::player_bar::tests::{FIRST_TRACK, deliver, last_command, player_bar};
    use crate::app_shell::test_support::{
        FakeConnector, MemorySettings, OUTPUT_DEVICES, OpenedAlbum, click, open_shell_with,
        output_device, saved_server,
    };
    use crate::settings_store::SettingsStore;

    const SPEAKERS: usize = 0;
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
        click(cx, opened.window, EXPAND_ID)?;
        cx.executor().advance_clock(SHEET_SLIDE);
        cx.run_until_parked();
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

    fn chip_label(opened: &OpenedAlbum, cx: &TestAppContext) -> Option<SharedString> {
        let bar = player_bar(opened, cx)?;
        Some(cx.read(|cx| bar.read(cx).output_label()))
    }

    fn device_name(index: usize) -> Option<SharedString> {
        output_device(index).map(|device| device.name.into())
    }

    #[gpui::test]
    fn the_chip_names_the_system_default_device(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = start(cx, &settings);
        assert!(opened.is_some(), "the sheet opens on the first track");
        let Some(opened) = opened else { return };

        assert!(shows(&opened, cx, OUTPUT_CHIP_ID.into()));
        assert_eq!(chip_label(&opened, cx), device_name(SPEAKERS));
    }

    #[gpui::test]
    fn the_chip_opens_one_floating_chip_per_device(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = start(cx, &settings);
        assert!(opened.is_some(), "the sheet opens on the first track");
        let Some(opened) = opened else { return };

        click(cx, opened.window, OUTPUT_CHIP_ID);

        assert!(shows(&opened, cx, OUTPUT_MENU_ID.into()));
        for index in 0..OUTPUT_DEVICES.len() {
            assert!(shows(&opened, cx, output_option_id(index)));
        }
        assert!(!shows(&opened, cx, output_option_id(OUTPUT_DEVICES.len())));
    }

    #[gpui::test]
    fn choosing_a_device_switches_playback_and_remembers_it(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = start(cx, &settings);
        assert!(opened.is_some(), "the sheet opens on the first track");
        let Some(opened) = opened else { return };
        let headphones = output_device(HEADPHONES).map(|device| device.id);

        click(cx, opened.window, OUTPUT_CHIP_ID);
        click(cx, opened.window, output_option_id(HEADPHONES));

        assert_eq!(
            last_command(&opened),
            Some(Command::SetOutputDevice(headphones.clone()))
        );
        assert_eq!(settings.saved_output_device(), headphones);
        assert_eq!(chip_label(&opened, cx), device_name(HEADPHONES));
        assert!(!shows(&opened, cx, OUTPUT_MENU_ID.into()));
    }

    #[gpui::test]
    fn choosing_the_playing_device_changes_nothing(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = start(cx, &settings);
        assert!(opened.is_some(), "the sheet opens on the first track");
        let Some(opened) = opened else { return };
        let before = last_command(&opened);

        click(cx, opened.window, OUTPUT_CHIP_ID);
        click(cx, opened.window, output_option_id(SPEAKERS));

        assert_eq!(last_command(&opened), before);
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
        assert!(opened.is_some(), "the sheet opens on the first track");
        let Some(opened) = opened else { return };

        assert!(
            opened
                .connector
                .player
                .commands()
                .contains(&Command::SetOutputDevice(headphones))
        );
        assert_eq!(chip_label(&opened, cx), device_name(HEADPHONES));
    }
}
