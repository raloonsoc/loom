use loom_domain::{MusicFolderId, ScanStatus, Share};
use rune::{Cursor, Cx, El, Spring, Tx, col, icon, row, text};

use super::controls::{BORDER_WIDTH, NORMAL, ROW_MIN_HEIGHT, TOP_BORDER_SIDES, note, titled_card};
use super::history;
use crate::theme::gpui_text_style;
use crate::visual::hoverable;
use crate::{ActiveTheme, IconName, LibraryContent, Palette, Shell, header_button};

const FOLDERS_TITLE: &str = "Music folders";
const FOLDERS_CAPTION: &str = "Limit albums, artists, search and mixes to one folder";
const ONE_FOLDER_NOTE: &str = "This server keeps all its music in one folder.";
const ALL_FOLDERS_ID: &str = "music-folder-all";
const ALL_FOLDERS_LABEL: &str = "All folders";
const FOLDER_KEY_PREFIX: &str = "music-folder";
const FOLDERS_GAP: f32 = 24.0;

const FOLDER_ROW_HEIGHT: f32 = 44.0;
const FOLDER_ROW_PADDING_X: f32 = 16.0;
const FOLDER_ROW_GAP: f32 = 12.0;
const FOLDER_TEXT_SIZE: f32 = 14.0;
const FOLDER_ICON_SIZE: f32 = 16.0;

const SCAN_TITLE: &str = "Library scan";
const SCAN_CAPTION: &str = "Scan the server's folders to pick up music you have added.";
const START_SCAN_ID: &str = "library-scan-start";
const START_SCAN_LABEL: &str = "Scan now";
const NOT_SCANNING_LABEL: &str = "Not scanning";
const SCAN_ROW_GAP: f32 = 12.0;

const SHARED_LINKS_TITLE: &str = "Shared links";
const SHARED_LINKS_CAPTION: &str =
    "Anyone with one of these links can listen without an account. Click one to copy it.";
const EMPTY_SHARES_NOTE: &str = "Nothing shared yet. Use Share link on an album or a track.";
const LINK_KEY_PREFIX: &str = "shared-link";
const LINK_ROW_HEIGHT: f32 = 52.0;
const LINK_ROW_GAP: f32 = 12.0;
const LINK_NAME_SIZE: f32 = 14.0;
const LINK_DETAIL_SIZE: f32 = 12.0;
const VISIT_ONE: u32 = 1;
const MIDDLE_DOT: &str = " · ";

fn separated_row(palette: &Palette) -> El {
    let element = hoverable(row(), palette).border_layout();
    match palette.contrast.theme() {
        Some(_) => element.border(BORDER_WIDTH, palette.border.into()),
        None => element.border_sides(TOP_BORDER_SIDES, palette.border.into()),
    }
}

pub(super) fn render(
    shell: &Shell,
    content: &LibraryContent,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let LibraryContent::Ready(browser) = content else {
        return row();
    };
    let mut cards = Vec::new();
    if let Some(scan) = scan_card(&browser.scan, cx, theme, scale) {
        cards.push(scan);
    }
    cards.push(folders_card(
        browser.folders.choices(),
        browser.folders.chosen.as_ref(),
        theme,
        scale,
    ));
    cards.push(history::card(
        shell.settings.history_recording,
        browser.confirming_history_deletion,
        theme,
        scale,
    ));
    if let Some(shares) = shared_links_card(
        browser.extras.shares.available(),
        &browser.extras.shares.list,
        theme,
        scale,
    ) {
        cards.push(shares);
    }
    col().w_full().gap(FOLDERS_GAP).children(cards)
}

fn scan_card(
    scan: &crate::shell::LibraryScan,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: f32,
) -> Option<El> {
    let status = scan.status.as_ref()?;
    let palette = &theme.palette;
    let start = scan.can_start().then(|| {
        header_button(
            START_SCAN_ID,
            IconName::Refresh,
            START_SCAN_LABEL,
            palette,
            cx,
            |shell: &mut Shell, _tx: &mut Tx| shell.start_scan(),
        )
    });
    Some(titled_card(
        SCAN_TITLE,
        Some(SCAN_CAPTION),
        [row()
            .w_full()
            .min_h(ROW_MIN_HEIGHT)
            .px(FOLDER_ROW_PADDING_X)
            .items_center()
            .justify_between()
            .gap(SCAN_ROW_GAP)
            .border_layout()
            .border_sides(TOP_BORDER_SIDES, palette.border.into())
            .child(
                col().grow(1.0).min_w(0.0).child(
                    text(status_label(status))
                        .w_full()
                        .wrap()
                        .font(gpui_text_style(FOLDER_TEXT_SIZE, NORMAL, scale))
                        .color(palette.text.into()),
                ),
            )
            .children(start)],
        palette,
        scale,
    ))
}

fn status_label(status: &ScanStatus) -> String {
    match status {
        ScanStatus::Scanning { scanned } => format!("Scanning… {scanned} files so far"),
        ScanStatus::Idle {
            tracks: Some(tracks),
        } => format!("{} tracks in the library", tracks.0),
        ScanStatus::Idle { tracks: None } => NOT_SCANNING_LABEL.to_owned(),
    }
}

fn folders_card(
    choices: &[loom_domain::MusicFolder],
    chosen: Option<&MusicFolderId>,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    if choices.is_empty() {
        return titled_card(
            FOLDERS_TITLE,
            Some(FOLDERS_CAPTION),
            [note(ONE_FOLDER_NOTE, palette, scale)],
            palette,
            scale,
        );
    }
    let mut rows = vec![folder_row(
        ALL_FOLDERS_ID.to_owned(),
        ALL_FOLDERS_LABEL.to_owned(),
        None,
        chosen.is_none(),
        theme,
        scale,
    )];
    for (index, folder) in choices.iter().enumerate() {
        let folder_id = folder.id.clone();
        let selected = chosen == Some(&folder_id);
        rows.push(folder_row(
            folder_choice_id(index),
            folder.name.clone(),
            Some(folder_id),
            selected,
            theme,
            scale,
        ));
    }
    titled_card(FOLDERS_TITLE, Some(FOLDERS_CAPTION), rows, palette, scale)
}

pub(super) fn folder_choice_id(index: usize) -> String {
    format!("{FOLDER_KEY_PREFIX}-{index}")
}

fn folder_row(
    key: String,
    name: String,
    folder: Option<MusicFolderId>,
    selected: bool,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let mut row_el = separated_row(palette)
        .key(key)
        .h(FOLDER_ROW_HEIGHT)
        .px(FOLDER_ROW_PADDING_X)
        .items_center()
        .gap(FOLDER_ROW_GAP)
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .on_press(move |shell: &mut Shell, _tx: &mut Tx| {
            shell.choose_music_folder(folder.clone());
        })
        .focusable(false)
        .child(icon(IconName::Folder.icon(), FOLDER_ICON_SIZE).color(palette.muted_text.into()))
        .child(
            col().grow(1.0).min_w(0.0).child(
                text(name)
                    .truncate()
                    .motion(Spring::NONE)
                    .font(gpui_text_style(FOLDER_TEXT_SIZE, NORMAL, scale))
                    .color(palette.text.into()),
            ),
        );
    if selected {
        row_el =
            row_el.child(icon(IconName::Check.icon(), FOLDER_ICON_SIZE).color(palette.text.into()));
    }
    row_el
}

fn shared_links_card(
    available: bool,
    list: &[Share],
    theme: &ActiveTheme,
    scale: f32,
) -> Option<El> {
    if !available {
        return None;
    }
    let palette = &theme.palette;
    let rows: Vec<El> = if list.is_empty() {
        vec![note(EMPTY_SHARES_NOTE, palette, scale)]
    } else {
        list.iter()
            .enumerate()
            .map(|(index, share)| link_row(index, share, palette, scale))
            .collect()
    };
    Some(titled_card(
        SHARED_LINKS_TITLE,
        Some(SHARED_LINKS_CAPTION),
        rows,
        palette,
        scale,
    ))
}

fn link_row(index: usize, share: &Share, palette: &Palette, scale: f32) -> El {
    let name = share
        .description
        .clone()
        .unwrap_or_else(|| share.url.clone());
    let detail = share_detail(share);
    separated_row(palette)
        .key(format!("{LINK_KEY_PREFIX}-{index}"))
        .h(LINK_ROW_HEIGHT)
        .px(FOLDER_ROW_PADDING_X)
        .items_center()
        .gap(LINK_ROW_GAP)
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .on_press(move |shell: &mut Shell, tx: &mut Tx| shell.copy_share(index, tx))
        .focusable(false)
        .child(icon(IconName::Share.icon(), FOLDER_ICON_SIZE).color(palette.muted_text.into()))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(name)
                        .w_full()
                        .truncate()
                        .motion(Spring::NONE)
                        .font(gpui_text_style(LINK_NAME_SIZE, NORMAL, scale))
                        .color(palette.text.into()),
                )
                .child(
                    text(detail)
                        .w_full()
                        .truncate()
                        .motion(Spring::NONE)
                        .font(gpui_text_style(LINK_DETAIL_SIZE, NORMAL, scale))
                        .color(palette.muted_text.into()),
                ),
        )
}

fn share_detail(share: &Share) -> String {
    let visits = if share.visits == VISIT_ONE {
        format!("{VISIT_ONE} visit")
    } else {
        format!("{} visits", share.visits)
    };
    format!("{}{MIDDLE_DOT}{visits}", share.url)
}
