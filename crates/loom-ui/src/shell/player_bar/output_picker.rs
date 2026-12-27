use std::io;
use std::sync::Arc;

use loom_audio::Command;
use loom_domain::{OutputConnection, OutputDevice, OutputDeviceId, OutputDevices, OutputKind};
use rune::{Align, Cursor, El, Side, Spring, Transition, Tx, col, icon, row, text};

use super::Shell;
use crate::theme::gpui_text_style;
use crate::visual::button_press;
use crate::visual::truncated_text;
use crate::{ActiveTheme, Change, IconName, Palette, Task, glass_surface};

pub(super) const OUTPUT_CHIP_KEY: &str = "now-playing-output";
pub(super) const OUTPUT_MENU_KEY: &str = "now-playing-output-menu";
pub(super) const OUTPUT_OPTION_PREFIX: &str = "now-playing-output-option";
pub(super) const LOADING_LABEL: &str = "Looking for audio outputs…";
pub(super) const FAILED_LABEL: &str = "Couldn't list the audio outputs.";
pub(super) const OUTPUT_TASK: &str = "loom-list-audio-outputs";
const SYSTEM_DEFAULT_LABEL: &str = "System default";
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
const NORMAL: f32 = 400.0;
const MEDIUM: f32 = 500.0;
const SEMIBOLD: f32 = 600.0;

#[derive(Default)]
enum Listing {
    #[default]
    Unknown,
    Ready(OutputDevices),
    Failed,
}

#[derive(Clone, Copy)]
enum MenuAnchor {
    Chip,
    Point([f32; 2]),
}

#[derive(Default)]
pub(super) struct OutputPicker {
    listing: Listing,
    anchor: Option<MenuAnchor>,
    refreshing: Option<Task>,
}

impl Shell {
    #[must_use]
    pub fn render_playback_output(&self, theme: &ActiveTheme, scale: f32) -> Option<El> {
        let player = self.player()?;
        let playing = player.output.playing(self.output_device.as_ref());
        let palette = &theme.palette;
        let label = self.playback_output_label()?;
        let glyph = playing.map_or(IconName::Speaker, |device| kind_icon(device.kind));

        Some(button_press(
            row()
                .key(OUTPUT_CHIP_KEY)
                .shrink_by(0.0)
                .h(CHIP_HEIGHT)
                .max_w(CHIP_MAX_WIDTH)
                .px(CHIP_PADDING_X)
                .items_center()
                .gap(CHIP_GAP)
                .radius(CHIP_HEIGHT / 2.0)
                .fill(palette.icon_surface.into())
                .hover_fill(palette.hover_background.into())
                .motion(Spring::NONE)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(label)
                .on_press(|shell: &mut Self, tx: &mut Tx| shell.toggle_output_picker(tx))
                .child(icon(glyph.icon(), CHIP_ICON_SIZE).color(palette.muted_text.into()))
                .child(
                    truncated_text(label)
                        .min_w(0.0)
                        .font(gpui_text_style(CHIP_TEXT_SIZE, NORMAL, scale))
                        .color(palette.text.into()),
                ),
        ))
    }

    #[must_use]
    pub fn render_playback_output_menu(&self, theme: &ActiveTheme, scale: f32) -> Option<El> {
        let output = &self.player()?.output;
        let anchor = output.anchor?;
        let palette = &theme.palette;
        let menu = match anchor {
            MenuAnchor::Chip => col().key(OUTPUT_MENU_KEY).anchored(
                OUTPUT_CHIP_KEY,
                Side::Top,
                Align::End,
                MENU_OFFSET_Y,
            ),
            MenuAnchor::Point(point) => col().key(OUTPUT_MENU_KEY).anchored_rect(
                [point[0], point[1], 0.0, 0.0],
                Side::Top,
                Align::End,
                MENU_OFFSET_Y,
            ),
        }
        .hit()
        .gap(MENU_GAP)
        .items_end()
        .transition(Transition::none())
        .on_background_press(|_: &mut Self, tx: &mut Tx| tx.live_only())
        .anchored_margin(WINDOW_MARGIN);
        let menu = match &output.listing {
            Listing::Unknown => menu.child(status(LOADING_LABEL, palette, scale)),
            Listing::Failed => menu.child(status(FAILED_LABEL, palette, scale)),
            Listing::Ready(listed) => {
                let current = output.playing(self.output_device.as_ref());
                menu.children(listed.devices.iter().enumerate().map(|(index, device)| {
                    let playing = current.is_some_and(|playing| playing.id == device.id);
                    option(index, device, playing, palette, scale)
                }))
            }
        };
        Some(
            col()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .transition(Transition::none())
                .child(
                    rune::el()
                        .w_full()
                        .h_full()
                        .transition(Transition::none())
                        .on_press(|shell: &mut Self, _: &mut Tx| shell.close_output_picker()),
                )
                .child(menu),
        )
    }

    pub(super) fn output_picker_is_open(&self) -> bool {
        self.player()
            .is_some_and(|player| player.output.anchor.is_some())
    }

    pub fn close_output_picker(&mut self) {
        if let Some(player) = self.player_mut() {
            player.output.close();
        }
    }

    pub(in crate::shell) fn refresh_playback_outputs(&mut self) {
        match self.list_outputs() {
            Ok(task) => {
                if let Some(player) = self.player_mut() {
                    player.output.refreshing = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule listing audio outputs");
                if let Some(player) = self.player_mut() {
                    player.output.listing = Listing::Failed;
                }
            }
        }
    }

    #[must_use]
    pub(in crate::shell) fn playback_output_label(&self) -> Option<&str> {
        let player = self.player()?;
        Some(
            player
                .output
                .playing(self.output_device.as_ref())
                .map_or(SYSTEM_DEFAULT_LABEL, |device| device.name.as_str()),
        )
    }

    fn toggle_output_picker(&mut self, tx: &mut Tx) {
        let anchor = tx.press_point().map_or(MenuAnchor::Chip, |point| {
            MenuAnchor::Point([point.window_x, point.window_y])
        });
        let Some(browser) = self.browser_mut() else {
            return;
        };
        let Some(player) = browser.player.as_mut() else {
            return;
        };
        if player.output.anchor.take().is_some() {
            return;
        }
        player.output.anchor = Some(anchor);
        self.refresh_playback_outputs();
    }

    fn list_outputs(&self) -> io::Result<Task> {
        let Some(browser) = self.browser() else {
            return Err(io::Error::other("the library is not open"));
        };
        let Some(player) = browser.player.as_ref() else {
            return Err(io::Error::other("the playback bar is not available"));
        };
        let owner = browser.id;
        let control = Arc::clone(&player.control);
        self.background.run(
            OUTPUT_TASK,
            move || control.output_devices(),
            move |shell, result, _| {
                let Some(player) = shell
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.player.as_mut())
                else {
                    return Change::Silent;
                };
                player.output.listing = match result {
                    Ok(listing) => Listing::Ready(listing),
                    Err(error) => {
                        tracing::warn!(%error, "could not list the audio outputs");
                        Listing::Failed
                    }
                };
                Change::Visible
            },
        )
    }

    fn choose_playback_output(&mut self, device: OutputDeviceId) {
        let Some(player) = self.player() else {
            return;
        };
        let current = player
            .output
            .playing(self.output_device.as_ref())
            .map(|playing| playing.id.clone());
        self.close_output_picker();
        if current.as_ref() == Some(&device) {
            return;
        }
        self.send_playback(Command::SetOutputDevice(Some(device.clone())));
        self.remember_output_device(Some(device));
    }
}

impl OutputPicker {
    pub(super) fn close(&mut self) {
        self.anchor = None;
    }

    fn playing(&self, chosen: Option<&OutputDeviceId>) -> Option<&OutputDevice> {
        match &self.listing {
            Listing::Ready(listed) => listed.playing(chosen),
            Listing::Unknown | Listing::Failed => None,
        }
    }
}

fn option(index: usize, device: &OutputDevice, current: bool, palette: &Palette, scale: f32) -> El {
    let tone = if current {
        palette.text
    } else {
        palette.muted_text
    };
    let id = device.id.clone();
    glass_surface(
        row()
            .key(format!("{OUTPUT_OPTION_PREFIX}-{index}"))
            .h(OPTION_HEIGHT)
            .max_w(OPTION_MAX_WIDTH)
            .px(OPTION_PADDING_X)
            .items_center()
            .gap(OPTION_GAP)
            .cursor(Cursor::Pointer)
            .role("button")
            .transition(Transition::none())
            .hover_group_pointer()
            .on_press(move |shell: &mut Shell, _: &mut Tx| shell.choose_playback_output(id.clone()))
            .child(
                icon(kind_icon(device.kind).icon(), OPTION_ICON_SIZE)
                    .color(tone.into())
                    .group_opacity(1.0, HOVER_OPACITY),
            )
            .child(
                truncated_text(&device.name)
                    .min_w(0.0)
                    .font(gpui_text_style(
                        OPTION_TEXT_SIZE,
                        if current { MEDIUM } else { NORMAL },
                        scale,
                    ))
                    .color(tone.into())
                    .group_opacity(1.0, HOVER_OPACITY),
            )
            .children(connection_tag(device.connection).map(|tag| {
                text(tag)
                    .font(gpui_text_style(TAG_SIZE, SEMIBOLD, scale))
                    .color(palette.muted_text.into())
                    .group_opacity(1.0, HOVER_OPACITY)
            }))
            .children(current.then(|| {
                icon(IconName::Check.icon(), OPTION_ICON_SIZE)
                    .color(palette.accent.into())
                    .group_opacity(1.0, HOVER_OPACITY)
            })),
        OPTION_RADIUS,
        palette,
    )
}

fn status(label: &'static str, palette: &Palette, scale: f32) -> El {
    glass_surface(
        row()
            .h(OPTION_HEIGHT)
            .px(OPTION_PADDING_X)
            .items_center()
            .transition(Transition::none())
            .child(
                text(label)
                    .font(gpui_text_style(OPTION_TEXT_SIZE, NORMAL, scale))
                    .color(palette.muted_text.into()),
            ),
        OPTION_RADIUS,
        palette,
    )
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
