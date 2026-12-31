use loom_domain::Folder;
use rune::{Cursor, Cx, El, ScrollSpec, Spring, Tx, col, icon, row, text};

use super::super::album_tile::PAGE_PADDING;
use super::super::{PageScroll, Shell};
use super::{
    BACK_ID, BACK_LABEL, FOLDERS_HEADING, FolderLoad, FolderView, PLAY_FOLDER_ID, PLAY_LABEL,
    ROOT_TITLE, SONGS_HEADING, folder_row_id, summary,
};
use crate::theme::gpui_text_style;
use crate::visual::fade_edges;
use crate::visual::hoverable;
use crate::{ActiveTheme, IconName, Palette, header_button, page_section, status_text};

const PAGE_ID: &str = "folders-page";
const FOLDERS_SECTION_KEY: &str = "folders-section-folders";
const SONGS_SECTION_KEY: &str = "folders-section-songs";
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const SECTION_GAP: f32 = 32.0;
const HEADER_GAP: f32 = 4.0;
const ACTIONS_GAP: f32 = 8.0;
const TITLE_SIZE: f32 = 32.0;
const TITLE_WEIGHT: f32 = 700.0;
const SUBTITLE_SIZE: f32 = 14.0;
const SUBTITLE_WEIGHT: f32 = 400.0;
const ROW_HEIGHT: f32 = 40.0;
const ROW_PADDING_X: f32 = 12.0;
const ROW_GAP: f32 = 12.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_TEXT_SIZE: f32 = 14.0;
const ROW_TEXT_WEIGHT: f32 = 400.0;
const ROW_ICON_SIZE: f32 = 16.0;
const LOADING_LABEL: &str = "Loading folder…";
const FAILED_LABEL: &str = "Couldn't open this folder.";
const EMPTY_LABEL: &str = "This folder is empty.";

pub(in crate::shell) fn render(
    shell: &Shell,
    cx: &Cx<Shell>,
    scroll: &PageScroll,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let Some(view) = shell.browser().map(|browser| &browser.extras.folder_view) else {
        return rune::el();
    };
    let palette = theme.palette;
    let content = col()
        .key(PAGE_ID)
        .w_full()
        .padding(PAGE_PADDING)
        .pb(PAGE_BOTTOM_PADDING)
        .gap(SECTION_GAP)
        .child(header(view, cx, &palette, scale))
        .child(contents(view, cx, theme));
    let viewport = fade_edges(
        &palette,
        col()
            .w_full()
            .h_full()
            .scroll(ScrollSpec::default())
            .mount_whole()
            .fill(palette.page_surface.into())
            .child(content),
    );
    scroll.attach(viewport)
}

fn header(view: &FolderView, cx: &Cx<Shell>, palette: &Palette, scale: f32) -> El {
    let track_count = view.tracks.tracks().len();
    let folder_count = match &view.state {
        FolderLoad::Ready(folders) => folders.len(),
        FolderLoad::Loading | FolderLoad::Failed => 0,
    };
    let title = view
        .path
        .last()
        .map_or_else(|| ROOT_TITLE.to_owned(), |folder| folder.name.clone());
    let mut actions = row().gap(ACTIONS_GAP).items_center();
    if !view.path.is_empty() {
        actions = actions.child(header_button(
            BACK_ID,
            IconName::ChevronLeft,
            BACK_LABEL,
            palette,
            cx,
            |shell: &mut Shell, _: &mut Tx| shell.folder_back(),
        ));
    }
    if track_count > 0 {
        actions = actions.child(header_button(
            PLAY_FOLDER_ID,
            IconName::Play,
            PLAY_LABEL,
            palette,
            cx,
            |shell: &mut Shell, _: &mut Tx| shell.play_folder(),
        ));
    }
    row()
        .w_full()
        .items_end()
        .justify_between()
        .child(
            col()
                .gap(HEADER_GAP)
                .child(
                    text(title)
                        .wrap()
                        .font(gpui_text_style(TITLE_SIZE, TITLE_WEIGHT, scale))
                        .color(palette.text.into()),
                )
                .child(
                    text(summary(folder_count, track_count))
                        .wrap()
                        .font(gpui_text_style(SUBTITLE_SIZE, SUBTITLE_WEIGHT, scale))
                        .color(palette.muted_text.into()),
                ),
        )
        .child(actions)
}

fn contents(view: &FolderView, cx: &Cx<Shell>, theme: &ActiveTheme) -> El {
    let palette = &theme.palette;
    let scale = cx.env().scale;
    let folders = match &view.state {
        FolderLoad::Loading => return status_text(LOADING_LABEL, palette, scale),
        FolderLoad::Failed => return status_text(FAILED_LABEL, palette, scale),
        FolderLoad::Ready(folders) => folders,
    };
    let has_tracks = !view.tracks.tracks().is_empty();
    if folders.is_empty() && !has_tracks {
        return status_text(EMPTY_LABEL, palette, scale);
    }
    let mut sections = Vec::new();
    if !folders.is_empty() {
        let rows = col().w_full().children(
            folders
                .iter()
                .enumerate()
                .map(|(index, folder)| render_folder_row(index, folder, palette, scale)),
        );
        sections.push(page_section(FOLDERS_HEADING, rows, palette, scale).key(FOLDERS_SECTION_KEY));
    }
    if has_tracks {
        sections.push(
            page_section(SONGS_HEADING, view.tracks.render(cx, theme), palette, scale)
                .key(SONGS_SECTION_KEY),
        );
    }
    col().w_full().gap(SECTION_GAP).children(sections)
}

fn render_folder_row(index: usize, folder: &Folder, palette: &Palette, scale: f32) -> El {
    let style = gpui_text_style(ROW_TEXT_SIZE, ROW_TEXT_WEIGHT, scale);
    hoverable(row(), palette)
        .key(folder_row_id(index))
        .w_full()
        .h(ROW_HEIGHT)
        .shrink_by(0.0)
        .px(ROW_PADDING_X)
        .items_center()
        .gap(ROW_GAP)
        .radius(ROW_RADIUS)
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .on_press(move |shell: &mut Shell, _: &mut Tx| shell.open_folder(index))
        .focusable(false)
        .child(
            icon(IconName::Folder.icon(), ROW_ICON_SIZE)
                .shrink_by(0.0)
                .color(palette.muted_text.into()),
        )
        .child(
            col().grow(1.0).min_w(0.0).child(
                text(folder.name.clone())
                    .truncate()
                    .font(style)
                    .color(palette.text.into()),
            ),
        )
        .child(
            icon(IconName::ChevronRight.icon(), ROW_ICON_SIZE)
                .shrink_by(0.0)
                .color(palette.muted_text.into()),
        )
}
