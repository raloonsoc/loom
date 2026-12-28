use std::sync::Arc;

use loom_domain::HistoryRecording;
use rune::{El, Tx, row as h_row};

use super::controls::{Press, button, row, switch, titled_card};
use crate::background::Change;
use crate::{ActiveTheme, Shell};

const TITLE: &str = "Listening history";
const CAPTION: &str = "Made for you uses the songs you play. The history stays on this computer \
                       and is deleted when you sign out.";
const RECORDING_ID: &str = "history-recording";
const RECORDING_LABEL: &str = "Remember what I listen to";
const RECORDING_DESCRIPTION: &str =
    "When off, mixes use your library, your favorites and the history already saved";
const CLEAR_ID: &str = "history-clear";
const CLEAR_LABEL: &str = "Delete history";
const CLEAR_DESCRIPTION: &str = "Everything saved for this server. This can't be undone";
const CLEAR_BUTTON: &str = "Delete…";
const CONFIRM_ID: &str = "history-clear-confirm";
const CONFIRM_BUTTON: &str = "Delete history";
const CANCEL_ID: &str = "history-clear-cancel";
const CANCEL_BUTTON: &str = "Cancel";
const BUTTON_GAP: f32 = 8.0;
const CLEARED_NOTICE: &str = "Listening history deleted";
const FAILED_NOTICE: &str = "Couldn't delete the listening history";

pub(super) fn card(
    recording: HistoryRecording,
    confirming: bool,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let deletion = if confirming {
        h_row()
            .items_center()
            .gap(BUTTON_GAP)
            .child(button(
                CANCEL_ID,
                CANCEL_BUTTON,
                Press::Enabled(|shell, _| shell.set_confirming_history_deletion(false)),
                palette,
                scale,
            ))
            .child(button(
                CONFIRM_ID,
                CONFIRM_BUTTON,
                Press::Enabled(|shell, _| shell.delete_history()),
                palette,
                scale,
            ))
    } else {
        button(
            CLEAR_ID,
            CLEAR_BUTTON,
            Press::Enabled(|shell, _| shell.set_confirming_history_deletion(true)),
            palette,
            scale,
        )
    };
    titled_card(
        TITLE,
        Some(CAPTION),
        [
            row(
                RECORDING_LABEL,
                Some(RECORDING_DESCRIPTION),
                switch(
                    RECORDING_ID,
                    recording == HistoryRecording::On,
                    palette,
                    Press::Enabled(on_toggle_recording),
                ),
                palette,
                scale,
            ),
            row(
                CLEAR_LABEL,
                Some(CLEAR_DESCRIPTION),
                deletion,
                palette,
                scale,
            ),
        ],
        palette,
        scale,
    )
}

fn on_toggle_recording(shell: &mut Shell, _tx: &mut Tx) {
    let next = match shell.settings.history_recording {
        HistoryRecording::On => HistoryRecording::Off,
        HistoryRecording::Off => HistoryRecording::On,
    };
    shell.set_history_recording(next);
}

impl Shell {
    pub(in crate::shell) fn set_history_recording(&mut self, recording: HistoryRecording) {
        self.change_settings(|settings| settings.history_recording = recording);
        if let Some(player) = self.player_mut() {
            player.set_recording(recording);
        }
    }

    pub(super) fn set_confirming_history_deletion(&mut self, confirming: bool) {
        if let Some(browser) = self.browser_mut() {
            browser.confirming_history_deletion = confirming;
        }
    }

    fn delete_history(&mut self) {
        self.set_confirming_history_deletion(false);
        let Some(history) = self.browser().map(|browser| Arc::clone(&browser.history)) else {
            return;
        };
        self.saves.push_with(
            move || history.clear(),
            |shell, result| {
                let notice = match result {
                    Ok(()) => CLEARED_NOTICE,
                    Err(error) => {
                        tracing::warn!(%error, "could not delete the listening history");
                        FAILED_NOTICE
                    }
                };
                shell.show_notice(notice);
                Change::Visible
            },
        );
    }
}
