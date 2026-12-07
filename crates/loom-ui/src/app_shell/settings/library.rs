use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Context, ElementId, Entity, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, div, px, svg,
};
use loom_domain::MusicFolderId;

use super::controls::card;
use super::scan_card::scan_card;
use super::shared_links::shared_links_card;
use crate::app_shell::AppShell;
use crate::app_shell::library::LibraryContent;
use crate::app_shell::music_folders::MusicFolders;
use crate::assets::IconName;
use crate::theme::palette;

const FOLDERS_TITLE: &str = "Music folders";
const FOLDERS_SUBTITLE: &str = "Limit albums, artists, search and mixes to one folder";
const SINGLE_FOLDER: &str = "This server keeps all its music in one folder.";
const ALL_FOLDERS_LABEL: &str = "All folders";
pub(in crate::app_shell) const ALL_FOLDERS_ID: &str = "music-folder-all";
const FOLDER_ID_PREFIX: &str = "music-folder";

const CARD_GAP: f32 = 16.0;
const ROW_HEIGHT: f32 = 44.0;
const ROW_PADDING_X: f32 = 16.0;
const ROW_GAP: f32 = 12.0;
const ROW_TEXT_SIZE: f32 = 14.0;
const ICON_SIZE: f32 = 16.0;
const NOTE_PADDING_Y: f32 = 14.0;
const NOTE_TEXT_SIZE: f32 = 13.0;

pub(in crate::app_shell) fn folder_choice_id(index: usize) -> ElementId {
    ElementId::NamedInteger(FOLDER_ID_PREFIX.into(), index as u64)
}

impl AppShell {
    pub(super) fn render_library_settings(
        content: &LibraryContent,
        cx: &Context<Self>,
    ) -> AnyElement {
        let LibraryContent::Ready(browser) = content else {
            return div().into_any_element();
        };
        div()
            .flex()
            .flex_col()
            .gap(px(CARD_GAP))
            .children(scan_card(&browser.extras.scan, cx))
            .child(folders_card(&browser.extras.folders, cx))
            .children(shared_links_card(&browser.extras.shares, cx))
            .into_any_element()
    }
}

fn folders_card(folders: &Entity<MusicFolders>, cx: &App) -> impl IntoElement {
    let state = folders.read(cx);
    let choices = state.choices();
    if choices.is_empty() {
        return card(
            FOLDERS_TITLE,
            FOLDERS_SUBTITLE,
            [note(SINGLE_FOLDER, cx)],
            cx,
        );
    }
    let chosen = state.chosen.as_ref();
    let all = folder_row(
        ALL_FOLDERS_ID.into(),
        SharedString::new_static(ALL_FOLDERS_LABEL),
        (folders, None),
        chosen.is_none(),
        cx,
    );
    let rows = choices.iter().enumerate().map(|(index, folder)| {
        folder_row(
            folder_choice_id(index),
            SharedString::from(folder.name.clone()),
            (folders, Some(folder.id.clone())),
            chosen == Some(&folder.id),
            cx,
        )
    });
    card(
        FOLDERS_TITLE,
        FOLDERS_SUBTITLE,
        std::iter::once(all).chain(rows).collect::<Vec<_>>(),
        cx,
    )
}

fn folder_row(
    id: ElementId,
    name: SharedString,
    (folders, folder): (&Entity<MusicFolders>, Option<MusicFolderId>),
    selected: bool,
    cx: &App,
) -> AnyElement {
    let theme = palette(cx);
    let folders = folders.clone();
    div()
        .id(id)
        .test_support()
        .h(px(ROW_HEIGHT))
        .px(px(ROW_PADDING_X))
        .flex()
        .items_center()
        .gap(px(ROW_GAP))
        .border_t_1()
        .border_color(theme.border)
        .text_size(px(ROW_TEXT_SIZE))
        .cursor_pointer()
        .hover(move |style| style.bg(theme.hover_background))
        .on_click(move |_, _, cx| {
            folders.update(cx, |folders, cx| folders.choose(folder.clone(), cx));
        })
        .child(
            svg()
                .path(IconName::Folder.path())
                .size(px(ICON_SIZE))
                .text_color(theme.muted_text),
        )
        .child(div().flex_1().truncate().child(name))
        .when(selected, |row| {
            row.child(
                svg()
                    .path(IconName::Check.path())
                    .size(px(ICON_SIZE))
                    .text_color(theme.text),
            )
        })
        .into_any_element()
}

pub(super) fn note(text: &'static str, cx: &App) -> AnyElement {
    div()
        .px(px(ROW_PADDING_X))
        .py(px(NOTE_PADDING_Y))
        .border_t_1()
        .border_color(palette(cx).border)
        .text_size(px(NOTE_TEXT_SIZE))
        .text_color(palette(cx).muted_text)
        .child(text)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext};
    use loom_domain::{MusicFolderId, Server, ServerId};

    use super::{ALL_FOLDERS_ID, folder_choice_id};
    use crate::app_shell::library::LibraryContent;
    use crate::app_shell::settings::SettingsSection;
    use crate::app_shell::test_support::{
        AUDIOBOOKS_FOLDER, FakeConnector, FakeLibrary, MemorySettings, SERVER_ID, click,
        open_shell_with, saved_server,
    };
    use crate::app_shell::{AppShell, Screen};

    const AUDIOBOOKS_INDEX: usize = 1;
    const EVERY_ALBUM: usize = 3;
    const AUDIOBOOK_ALBUMS: usize = 1;

    struct Opened {
        window: AnyWindowHandle,
        shell: Entity<AppShell>,
        connector: Arc<FakeConnector>,
        settings: Arc<MemorySettings>,
    }

    fn open(cx: &mut TestAppContext, library: FakeLibrary, server: Server) -> Option<Opened> {
        let connector = Arc::new(FakeConnector::with_library(library));
        let settings = Arc::new(MemorySettings::default());
        let (window, shell) =
            open_shell_with(cx, Arc::clone(&connector), &settings, Some(server)).ok()?;
        cx.run_until_parked();
        Some(Opened {
            window,
            shell,
            connector,
            settings,
        })
    }

    fn open_library_settings(cx: &mut TestAppContext, opened: &Opened) {
        cx.update(|cx| {
            opened.shell.update(cx, |shell, cx| {
                shell.open_settings(SettingsSection::Library, cx);
            });
        });
        cx.run_until_parked();
    }

    fn shown_albums(cx: &TestAppContext, opened: &Opened) -> Option<usize> {
        cx.read(|cx| match &opened.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => Some(browser.grid.read(cx).album_count()),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }

    fn audiobooks() -> Option<MusicFolderId> {
        MusicFolderId::try_from(AUDIOBOOKS_FOLDER).ok()
    }

    #[gpui::test]
    fn choosing_a_folder_limits_the_albums_and_is_saved(cx: &mut TestAppContext) {
        let opened = saved_server()
            .ok()
            .and_then(|server| open(cx, FakeLibrary::with_music_folders(), server));
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert_eq!(shown_albums(cx, &opened), Some(EVERY_ALBUM));

        open_library_settings(cx, &opened);
        assert!(click(cx, opened.window, folder_choice_id(AUDIOBOOKS_INDEX)).is_some());

        assert_eq!(
            opened.connector.library.extras.chosen_folder(),
            audiobooks()
        );
        assert_eq!(shown_albums(cx, &opened), Some(AUDIOBOOK_ALBUMS));
        let server = ServerId::try_from(SERVER_ID).ok();
        let saved = opened.settings.saved_music_folders();
        assert_eq!(
            saved
                .iter()
                .map(|(id, folder)| (Some(id.clone()), folder.clone()))
                .collect::<Vec<_>>(),
            [(server, audiobooks())]
        );

        assert!(click(cx, opened.window, ALL_FOLDERS_ID).is_some());

        assert_eq!(opened.connector.library.extras.chosen_folder(), None);
        assert_eq!(shown_albums(cx, &opened), Some(EVERY_ALBUM));
    }

    #[gpui::test]
    fn a_saved_folder_limits_the_library_after_a_restart(cx: &mut TestAppContext) {
        let opened = saved_server().ok().and_then(|server| {
            let server = Server {
                music_folder: audiobooks(),
                ..server
            };
            open(cx, FakeLibrary::with_music_folders(), server)
        });
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        assert_eq!(
            opened.connector.library.extras.chosen_folder(),
            audiobooks()
        );
        assert_eq!(shown_albums(cx, &opened), Some(AUDIOBOOK_ALBUMS));
    }

    #[gpui::test]
    fn a_server_with_one_folder_offers_no_choice(cx: &mut TestAppContext) {
        let opened = saved_server()
            .ok()
            .and_then(|server| open(cx, FakeLibrary::default(), server));
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        open_library_settings(cx, &opened);
        let shown = cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(ALL_FOLDERS_ID).is_some()
        });

        assert_eq!(shown.ok(), Some(false));
    }
}
