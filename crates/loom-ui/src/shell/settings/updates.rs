use loom_domain::UpdateChannel;
use rune::{El, Tx, col, row as h_row, text};

use super::controls::{NORMAL, Press, button, card, note, row, switch};
use crate::shell::update_pill::{
    CheckSchedule, INSTALLED_VERSION, LastCheck, SelfUpdates, UpdateStage,
};
use crate::theme::gpui_text_style;
use crate::{ActiveTheme, Palette, Shell};

const CHECK_ID: &str = "settings-check-updates";
const INSTALL_ID: &str = "settings-install-update";
const NIGHTLY_ID: &str = "settings-nightly-builds";
const NIGHTLY_LABEL: &str = "Nightly builds";
const NIGHTLY_DESCRIPTION: &str = "Early versions built every night from the latest changes, which may be unstable. Turning this off keeps your version until a newer release.";
const VERSION_LABEL: &str = "Installed version";
const CHECK_LABEL: &str = "Check now";
const UPDATE_TO_NIGHTLY_LABEL: &str = "Update to nightly";
const RETRY_LABEL: &str = "Retry update";
const NEVER_CHECKED: &str = "Not checked for updates yet";
const CHECKING: &str = "Checking for updates…";
const UP_TO_DATE: &str = "Loom is up to date";
const CHECK_FAILED: &str = "Could not check for updates";
const LAST_CHECK_FAILED: &str = "The last check failed.";
const SELF_UPDATE_UNAVAILABLE: &str = "This copy of Loom doesn't update itself.";
const VERSION_SIZE: f32 = 13.0;
const BUTTON_GAP: f32 = 8.0;

struct Summary {
    headline: String,
    detail: Option<&'static str>,
}

pub(super) fn render(shell: &Shell, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    let mut rows = vec![version_row(palette, scale)];
    match shell.self_updates.as_ref() {
        Some(updates) => rows.extend([
            status_row(updates, theme, scale),
            nightly_row(shell.settings.update_channel, updates, palette, scale),
        ]),
        None => rows.push(note(SELF_UPDATE_UNAVAILABLE, palette, scale)),
    }
    col().w_full().child(card(rows, palette))
}

fn nightly_row(channel: UpdateChannel, updates: &SelfUpdates, palette: &Palette, scale: f32) -> El {
    let press = match (&updates.stage, channel) {
        (UpdateStage::Preparing(_), _) => Press::Disabled,
        (_, UpdateChannel::Stable) => Press::Enabled(|shell: &mut Shell, _: &mut Tx| {
            shell.switch_update_channel(UpdateChannel::Nightly);
        }),
        (_, UpdateChannel::Nightly) => Press::Enabled(|shell: &mut Shell, _: &mut Tx| {
            shell.switch_update_channel(UpdateChannel::Stable);
        }),
    };
    let control = switch(
        NIGHTLY_ID,
        channel == UpdateChannel::Nightly,
        palette,
        press,
    );
    row(
        NIGHTLY_LABEL,
        Some(NIGHTLY_DESCRIPTION),
        control,
        palette,
        scale,
    )
}

fn version_row(palette: &Palette, scale: f32) -> El {
    let version = text(INSTALLED_VERSION)
        .font(gpui_text_style(VERSION_SIZE, NORMAL, scale))
        .color(palette.muted_text.into());
    row(VERSION_LABEL, None, version, palette, scale)
}

fn status_row(updates: &SelfUpdates, theme: &ActiveTheme, scale: f32) -> El {
    let summary = summary(updates);
    let buttons = h_row()
        .items_center()
        .gap(BUTTON_GAP)
        .child(check_button(updates, theme, scale))
        .children(install_button(&updates.stage, theme, scale));
    row(
        &summary.headline,
        summary.detail,
        buttons,
        &theme.palette,
        scale,
    )
}

fn summary(updates: &SelfUpdates) -> Summary {
    let checking = matches!(updates.schedule, CheckSchedule::Running { .. });
    let detail = match updates.last_check {
        _ if checking => Some(CHECKING),
        LastCheck::Failed => Some(LAST_CHECK_FAILED),
        LastCheck::Never | LastCheck::Succeeded => None,
    };
    match &updates.stage {
        UpdateStage::Hidden => Summary {
            headline: idle_headline(checking, updates.last_check).to_owned(),
            detail: None,
        },
        UpdateStage::Available(update, _) => Summary {
            headline: format!("Version {} is available", update.version),
            detail,
        },
        UpdateStage::Preparing(update) => Summary {
            headline: format!("Downloading and installing version {}…", update.version),
            detail: None,
        },
        UpdateStage::Failed(update, _) => Summary {
            headline: format!("Version {} could not be installed", update.version),
            detail,
        },
    }
}

fn idle_headline(checking: bool, last_check: LastCheck) -> &'static str {
    match last_check {
        _ if checking => CHECKING,
        LastCheck::Never => NEVER_CHECKED,
        LastCheck::Succeeded => UP_TO_DATE,
        LastCheck::Failed => CHECK_FAILED,
    }
}

fn check_button(updates: &SelfUpdates, theme: &ActiveTheme, scale: f32) -> El {
    let busy = matches!(updates.schedule, CheckSchedule::Running { .. })
        || matches!(updates.stage, UpdateStage::Preparing(_));
    let press = if busy {
        Press::Disabled
    } else {
        Press::Enabled(|shell: &mut Shell, _: &mut Tx| shell.check_for_updates())
    };
    button(CHECK_ID, CHECK_LABEL, press, theme, scale)
}

fn install_button(stage: &UpdateStage, theme: &ActiveTheme, scale: f32) -> Option<El> {
    let label = match stage {
        UpdateStage::Available(update, _) if update.version.is_nightly() => {
            UPDATE_TO_NIGHTLY_LABEL.to_owned()
        }
        UpdateStage::Available(update, _) => format!("Update to {}", update.version),
        UpdateStage::Failed(..) => RETRY_LABEL.to_owned(),
        UpdateStage::Hidden | UpdateStage::Preparing(_) => return None,
    };
    let press = Press::Enabled(Shell::restart_to_update);
    Some(button(INSTALL_ID, label, press, theme, scale))
}
