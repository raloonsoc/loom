use std::sync::Arc;

use gpui_kit::{AppContext, Context, Task};
use loom_domain::OutputDeviceId;

use super::AppShell;

pub(super) struct OutputChoice {
    device: Option<OutputDeviceId>,
    saving: Option<Task<()>>,
}

impl OutputChoice {
    pub(super) const fn new(device: Option<OutputDeviceId>) -> Self {
        Self {
            device,
            saving: None,
        }
    }
}

impl AppShell {
    pub(super) fn remember_output_device(
        &mut self,
        device: Option<OutputDeviceId>,
        cx: &mut Context<Self>,
    ) {
        self.output.device.clone_from(&device);
        let store = Arc::clone(&self.settings_store);
        let previous = self.output.saving.take();
        self.output.saving = Some(cx.background_spawn(async move {
            if let Some(previous) = previous {
                previous.await;
            }
            if let Err(error) = store.save_output_device(device.as_ref()) {
                tracing::warn!(%error, "could not save the chosen audio output");
            }
        }));
    }

    pub(super) fn restore_output_device(&self, cx: &mut Context<Self>) {
        let Some(device) = self.output.device.clone() else {
            return;
        };
        let Some(bar) = self.player_bar().cloned() else {
            return;
        };
        bar.update(cx, |bar, _| bar.restore_output_device(device));
    }
}
