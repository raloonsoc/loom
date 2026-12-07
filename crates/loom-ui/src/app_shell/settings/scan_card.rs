use gpui_kit::{AnyElement, App, Entity, IntoElement, ParentElement, Styled, div, px};
use loom_domain::ScanStatus;

use super::controls::card;
use crate::app_shell::header_button::render_header_button;
use crate::app_shell::library_scan::LibraryScan;
use crate::assets::IconName;
use crate::theme::palette;

pub(in crate::app_shell) const START_SCAN_ID: &str = "library-scan-start";
const TITLE: &str = "Library scan";
const SUBTITLE: &str = "Scan the server's folders to pick up music you have added.";
const START_LABEL: &str = "Scan now";
const SCANNING_PREFIX: &str = "Scanning…";
const FILES_SO_FAR: &str = "files so far";
const TRACKS_SUFFIX: &str = "tracks in the library";
const IDLE_LABEL: &str = "Not scanning";

const ROW_MIN_HEIGHT: f32 = 52.0;
const ROW_PADDING_X: f32 = 16.0;
const ROW_GAP: f32 = 12.0;
const STATUS_SIZE: f32 = 14.0;

pub(super) fn scan_card(scan: &Entity<LibraryScan>, cx: &App) -> Option<AnyElement> {
    let state = scan.read(cx);
    let status = state.status?;
    let entity = scan.clone();
    let start = state.can_start().then(|| {
        render_header_button(
            START_SCAN_ID,
            IconName::Refresh,
            START_LABEL,
            move |_, _, cx| entity.update(cx, LibraryScan::start),
            cx,
        )
    });
    let row = div()
        .min_h(px(ROW_MIN_HEIGHT))
        .px(px(ROW_PADDING_X))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(ROW_GAP))
        .border_t_1()
        .border_color(palette(cx).border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(STATUS_SIZE))
                .child(status_label(status)),
        )
        .children(start)
        .into_any_element();
    Some(card(TITLE, SUBTITLE, [row], cx).into_any_element())
}

fn status_label(status: ScanStatus) -> String {
    match status {
        ScanStatus::Scanning { scanned } => format!("{SCANNING_PREFIX} {scanned} {FILES_SO_FAR}"),
        ScanStatus::Idle {
            tracks: Some(tracks),
        } => format!("{} {TRACKS_SUFFIX}", tracks.0),
        ScanStatus::Idle { tracks: None } => IDLE_LABEL.to_owned(),
    }
}
