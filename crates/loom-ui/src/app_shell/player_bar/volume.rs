use std::time::Duration;

use gpui_kit::component::slider::SliderEvent;
use gpui_kit::{Context, Task, Window};
use loom_audio::Command;
use loom_domain::Volume;

use super::{PlayerBar, VolumeChanged, volume_at};

const VOLUME_SAVE_DELAY: Duration = Duration::from_millis(500);

pub(super) struct PendingVolume {
    volume: Volume,
    _save: Task<()>,
}

impl PlayerBar {
    pub(super) fn apply_volume(&self, volume: Volume, window: &mut Window, cx: &mut Context<Self>) {
        self.send(Command::SetVolume(volume));
        self.volume.update(cx, |slider, cx| {
            slider.set_value(f32::from(volume.percent()), window, cx);
        });
    }

    pub(super) fn set_volume_from_system(
        &mut self,
        volume: Volume,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_volume(volume, window, cx);
        self.save_volume_later(volume, cx);
    }

    pub(in crate::app_shell) fn set_volume_from_settings(
        &mut self,
        volume: Volume,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pending_volume = None;
        self.apply_volume(volume, window, cx);
    }

    pub(in crate::app_shell) fn take_pending_volume(&mut self) -> Option<Volume> {
        self.pending_volume.take().map(|pending| pending.volume)
    }

    pub(super) fn on_volume_slider(&mut self, event: &SliderEvent, cx: &mut Context<Self>) {
        match event {
            SliderEvent::Change(value) => {
                if let Some(volume) = volume_at(value.end()) {
                    self.send(Command::SetVolume(volume));
                }
            }
            SliderEvent::Release(value) => {
                if let Some(volume) = volume_at(value.end()) {
                    self.pending_volume = None;
                    self.send(Command::SetVolume(volume));
                    cx.emit(VolumeChanged(volume));
                }
            }
        }
    }

    fn save_volume_later(&mut self, volume: Volume, cx: &mut Context<Self>) {
        let delay = cx.background_executor().timer(VOLUME_SAVE_DELAY);
        let save = cx.spawn(async move |bar, cx| {
            delay.await;
            let saved = bar.update(cx, |bar, cx| {
                if let Some(volume) = bar.take_pending_volume() {
                    cx.emit(VolumeChanged(volume));
                }
            });
            if saved.is_err() {
                tracing::debug!("the player bar closed before the volume was saved");
            }
        });
        self.pending_volume = Some(PendingVolume {
            volume,
            _save: save,
        });
    }
}
