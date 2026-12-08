use std::sync::Arc;

use gpui_kit::{
    AnyElement, AppContext, Context, ElementId, Entity, EventEmitter, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Task, TestSupportExt, Window, div, px, svg,
};
use loom_domain::{Folder, FolderContents};
use loom_subsonic::SubsonicError;

use super::action_menu::ActionMenu;
use super::album_tile::OpenArtist;
use super::cover_cache::CoverCache;
use super::header_button::render_header_button;
use super::page_section::{render_section, render_status};
use super::player_bar::PlayerBar;
use super::track_table::{RowEditing, TableHeight, TrackTable};
use crate::assets::IconName;
use crate::music_library::MusicLibrary;
use crate::theme::palette;

const PAGE_ID: &str = "folders-page";
const TRACKS_LIST_ID: &str = "folder-track";
const FOLDER_ROW_PREFIX: &str = "folder-entry";
pub(super) const BACK_ID: &str = "folder-back";
pub(super) const PLAY_FOLDER_ID: &str = "folder-play";
const ROOT_TITLE: &str = "Folders";
const BACK_LABEL: &str = "Back";
const PLAY_LABEL: &str = "Play";
const LOADING_LABEL: &str = "Loading folder…";
const FAILED_LABEL: &str = "Couldn't open this folder.";
const EMPTY_LABEL: &str = "This folder is empty.";
const FOLDERS_HEADING: &str = "Folders";
const SONGS_HEADING: &str = "Songs";
const SUMMARY_SEPARATOR: &str = " · ";
const FOLDER_NOUNS: (&str, &str) = ("folder", "folders");
const SONG_NOUNS: (&str, &str) = ("song", "songs");

const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const SECTION_GAP: f32 = 32.0;
const HEADER_GAP: f32 = 4.0;
const ACTIONS_GAP: f32 = 8.0;
const TITLE_SIZE: f32 = 32.0;
const SUBTITLE_SIZE: f32 = 14.0;
const ROW_HEIGHT: f32 = 40.0;
const ROW_PADDING_X: f32 = 12.0;
const ROW_GAP: f32 = 12.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_TEXT_SIZE: f32 = 14.0;
const ROW_ICON_SIZE: f32 = 16.0;

pub(super) fn folder_row_id(index: usize) -> ElementId {
    (FOLDER_ROW_PREFIX, index).into()
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum FolderLoad {
    Loading,
    Ready(Vec<Folder>),
    Failed,
}

pub(super) struct FolderView {
    scroll: ScrollHandle,
    library: Arc<dyn MusicLibrary>,
    tracks: Entity<TrackTable>,
    path: Vec<Folder>,
    state: FolderLoad,
    available: bool,
    loading: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<OpenArtist> for FolderView {}

impl FolderView {
    pub(super) fn new(
        library: Arc<dyn MusicLibrary>,
        covers: &Entity<CoverCache>,
        player: Option<Entity<PlayerBar>>,
        menu: &Entity<ActionMenu>,
        cx: &mut Context<Self>,
    ) -> Self {
        let tracks = cx.new(|cx| {
            TrackTable::new(TRACKS_LIST_ID, TableHeight::Content, player, cx)
                .with_menu(menu.clone(), RowEditing::Locked)
                .with_covers(covers.clone(), cx)
        });
        let subscriptions = [
            cx.observe(&tracks, |_, _, cx| cx.notify()),
            cx.subscribe(&tracks, |_, _, OpenArtist(id), cx| {
                cx.emit(OpenArtist(id.clone()));
            }),
        ];
        let mut view = Self {
            scroll: ScrollHandle::new(),
            library,
            tracks,
            path: Vec::new(),
            state: FolderLoad::Loading,
            available: false,
            loading: None,
            _subscriptions: subscriptions,
        };
        view.reload(cx);
        view
    }

    pub(super) const fn available(&self) -> bool {
        self.available
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        let library = Arc::clone(&self.library);
        let directory = self.path.last().map(|folder| folder.id.clone());
        let at_root = directory.is_none();
        self.loading = Some(cx.spawn(async move |view, cx| {
            let result = cx
                .background_spawn(async move {
                    match directory {
                        Some(directory) => library.music_directory(&directory),
                        None => library.folder_index(),
                    }
                })
                .await;
            if view
                .update(cx, |view, cx| view.finish_loading(result, at_root, cx))
                .is_err()
            {
                tracing::debug!("the folder view closed before its folder loaded");
            }
        }));
    }

    pub(super) fn show_root(&mut self, cx: &mut Context<Self>) {
        self.path.clear();
        self.show_loading(cx);
    }

    fn finish_loading(
        &mut self,
        result: Result<FolderContents, SubsonicError>,
        at_root: bool,
        cx: &mut Context<Self>,
    ) {
        let FolderContents { folders, tracks } = match result {
            Ok(contents) => contents,
            Err(error) => {
                tracing::warn!(%error, "could not open the folder");
                self.state = FolderLoad::Failed;
                cx.notify();
                return;
            }
        };
        if at_root {
            self.available = true;
        }
        self.tracks
            .update(cx, |table, cx| table.set_tracks(tracks, cx));
        self.state = FolderLoad::Ready(folders);
        cx.notify();
    }

    fn open(&mut self, index: usize, cx: &mut Context<Self>) {
        let FolderLoad::Ready(folders) = &self.state else {
            return;
        };
        let Some(folder) = folders.get(index).cloned() else {
            return;
        };
        self.path.push(folder);
        self.show_loading(cx);
    }

    fn back(&mut self, cx: &mut Context<Self>) {
        if self.path.pop().is_some() {
            self.show_loading(cx);
        }
    }

    fn show_loading(&mut self, cx: &mut Context<Self>) {
        self.state = FolderLoad::Loading;
        self.tracks
            .update(cx, |table, cx| table.set_tracks(Vec::new(), cx));
        self.reload(cx);
        cx.notify();
    }

    fn play(&self, cx: &mut Context<Self>) {
        self.tracks.update(cx, |table, cx| table.play_from(0, cx));
    }

    #[cfg(test)]
    pub(super) fn shown(&self, cx: &gpui_kit::App) -> Option<(Vec<String>, Vec<String>)> {
        let FolderLoad::Ready(folders) = &self.state else {
            return None;
        };
        Some((
            folders.iter().map(|folder| folder.name.clone()).collect(),
            self.tracks
                .read(cx)
                .tracks()
                .iter()
                .map(|track| track.title.clone())
                .collect(),
        ))
    }

    fn title(&self) -> SharedString {
        self.path.last().map_or_else(
            || SharedString::new_static(ROOT_TITLE),
            |folder| folder.name.clone().into(),
        )
    }

    fn render_header(&self, cx: &Context<Self>) -> impl IntoElement {
        let track_count = self.tracks.read(cx).tracks().len();
        let folder_count = match &self.state {
            FolderLoad::Ready(folders) => folders.len(),
            FolderLoad::Loading | FolderLoad::Failed => 0,
        };
        let entity = cx.entity();
        let back = (!self.path.is_empty()).then(|| {
            let entity = entity.clone();
            render_header_button(
                BACK_ID,
                IconName::ChevronLeft,
                BACK_LABEL,
                move |_, _, cx| entity.update(cx, FolderView::back),
                cx,
            )
        });
        let play = (track_count > 0).then(|| {
            render_header_button(
                PLAY_FOLDER_ID,
                IconName::Play,
                PLAY_LABEL,
                move |_, _, cx| entity.update(cx, |view, cx| view.play(cx)),
                cx,
            )
        });
        div()
            .flex()
            .items_end()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(HEADER_GAP))
                    .child(
                        div()
                            .text_size(px(TITLE_SIZE))
                            .font_weight(FontWeight::BOLD)
                            .child(self.title()),
                    )
                    .child(
                        div()
                            .text_size(px(SUBTITLE_SIZE))
                            .text_color(palette(cx).muted_text)
                            .child(summary(folder_count, track_count)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(ACTIONS_GAP))
                    .children(back)
                    .children(play),
            )
    }

    fn render_contents(&self, cx: &Context<Self>) -> AnyElement {
        let folders = match &self.state {
            FolderLoad::Loading => return render_status(LOADING_LABEL, cx),
            FolderLoad::Failed => return render_status(FAILED_LABEL, cx),
            FolderLoad::Ready(folders) => folders,
        };
        let has_tracks = !self.tracks.read(cx).tracks().is_empty();
        if folders.is_empty() && !has_tracks {
            return render_status(EMPTY_LABEL, cx);
        }
        let mut sections = Vec::new();
        if !folders.is_empty() {
            let rows = folders
                .iter()
                .enumerate()
                .map(|(index, folder)| render_folder_row(index, folder, cx));
            sections.push(render_section(
                FOLDERS_HEADING,
                div().flex().flex_col().children(rows),
            ));
        }
        if has_tracks {
            sections.push(render_section(SONGS_HEADING, self.tracks.clone()));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .children(sections)
            .into_any_element()
    }
}

fn render_folder_row(index: usize, folder: &Folder, cx: &Context<FolderView>) -> AnyElement {
    let theme = palette(cx);
    div()
        .id(folder_row_id(index))
        .test_support()
        .h(px(ROW_HEIGHT))
        .px(px(ROW_PADDING_X))
        .flex()
        .items_center()
        .gap(px(ROW_GAP))
        .rounded(px(ROW_RADIUS))
        .text_size(px(ROW_TEXT_SIZE))
        .cursor_pointer()
        .hover(move |style| style.bg(theme.hover_background))
        .on_click(cx.listener(move |view, _, _, cx| view.open(index, cx)))
        .child(
            svg()
                .path(IconName::Folder.path())
                .size(px(ROW_ICON_SIZE))
                .text_color(theme.muted_text),
        )
        .child(div().flex_1().truncate().child(folder.name.clone()))
        .child(
            svg()
                .path(IconName::ChevronRight.path())
                .size(px(ROW_ICON_SIZE))
                .text_color(theme.muted_text),
        )
        .into_any_element()
}

fn summary(folders: usize, songs: usize) -> String {
    [(folders, FOLDER_NOUNS), (songs, SONG_NOUNS)]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, (singular, plural))| {
            let noun = if count == 1 { singular } else { plural };
            format!("{count} {noun}")
        })
        .collect::<Vec<_>>()
        .join(SUMMARY_SEPARATOR)
}

impl Render for FolderView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id(PAGE_ID)
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .p(px(PAGE_PADDING))
            .pb(px(PAGE_BOTTOM_PADDING))
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .bg(palette(cx).surface)
            .child(self.render_header(cx))
            .child(self.render_contents(cx))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext};
    use loom_audio::Command;
    use loom_domain::PlaybackQueue;

    use super::{BACK_ID, FolderView, PLAY_FOLDER_ID, folder_row_id, summary};
    use crate::app_shell::library::LibraryContent;
    use crate::app_shell::sidebar::LibraryView;
    use crate::app_shell::test_support::{
        ALBUM_DIRECTORY, ARTIST_DIRECTORY, FakeConnector, FakeLibrary, LOOSE_TRACKS, click,
        open_shell, saved_server,
    };
    use crate::app_shell::{AppShell, Screen};

    struct Opened {
        window: AnyWindowHandle,
        shell: Entity<AppShell>,
        connector: Arc<FakeConnector>,
    }

    fn open(cx: &mut TestAppContext, library: FakeLibrary) -> Option<Opened> {
        let connector = Arc::new(FakeConnector::with_library(library));
        let server = saved_server().ok()?;
        let (window, shell) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
        cx.run_until_parked();
        Some(Opened {
            window,
            shell,
            connector,
        })
    }

    fn shown(cx: &TestAppContext, opened: &Opened) -> Option<(Vec<String>, Vec<String>)> {
        cx.read(|cx| match &opened.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser.extras.folder_view.read(cx).shown(cx),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }

    fn view_entry_shown(cx: &mut TestAppContext, opened: &Opened) -> Option<bool> {
        cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(LibraryView::Folders.entry_id()).is_some()
        })
        .ok()
    }

    fn played_queue(opened: &Opened) -> Option<PlaybackQueue> {
        opened
            .connector
            .player
            .commands()
            .into_iter()
            .rev()
            .find_map(|command| match command {
                Command::Play(queue) => Some(queue),
                _ => None,
            })
    }

    #[test]
    fn summarizes_folders_and_songs() {
        assert_eq!(summary(2, 1), "2 folders · 1 song");
        assert_eq!(summary(0, 0), "");
    }

    #[gpui::test]
    fn opening_a_nested_folder_shows_its_subfolders_and_tracks(cx: &mut TestAppContext) {
        let opened = open(cx, FakeLibrary::default());
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, LibraryView::Folders.entry_id()).is_some());
        assert_eq!(
            shown(cx, &opened),
            Some((vec![ARTIST_DIRECTORY.to_owned()], Vec::new()))
        );

        assert!(click(cx, opened.window, folder_row_id(0)).is_some());
        let nested = shown(cx, &opened);
        assert_eq!(
            nested.as_ref().map(|(folders, _)| folders.clone()),
            Some(vec![ALBUM_DIRECTORY.to_owned()])
        );
        assert_eq!(nested.map(|(_, tracks)| tracks.len()), Some(LOOSE_TRACKS));

        assert!(click(cx, opened.window, BACK_ID).is_some());
        assert_eq!(
            shown(cx, &opened),
            Some((vec![ARTIST_DIRECTORY.to_owned()], Vec::new()))
        );
    }

    #[gpui::test]
    fn playing_a_folder_queues_its_tracks_without_its_subfolders(cx: &mut TestAppContext) {
        let opened = open(cx, FakeLibrary::default());
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert!(click(cx, opened.window, LibraryView::Folders.entry_id()).is_some());
        assert!(click(cx, opened.window, folder_row_id(0)).is_some());
        let expected = shown(cx, &opened).map(|(_, tracks)| tracks);

        assert!(click(cx, opened.window, PLAY_FOLDER_ID).is_some());

        let queued = played_queue(&opened).map(|queue| {
            queue
                .current()
                .into_iter()
                .chain(queue.upcoming())
                .map(|track| track.title.clone())
                .collect::<Vec<_>>()
        });
        assert_eq!(queued, expected);
    }

    #[gpui::test]
    fn a_server_without_folder_browsing_hides_the_entry(cx: &mut TestAppContext) {
        let opened = open(cx, FakeLibrary::without_folder_browsing());
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        assert_eq!(view_entry_shown(cx, &opened), Some(false));
    }

    #[gpui::test]
    fn a_server_with_folder_browsing_shows_the_entry(cx: &mut TestAppContext) {
        let opened = open(cx, FakeLibrary::default());
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        assert_eq!(view_entry_shown(cx, &opened), Some(true));
        let available = cx.read(|cx| match &opened.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => Some(FolderView::available(browser.extras.folder_view.read(cx))),
            Screen::Library { .. } | Screen::Connect(_) => None,
        });
        assert_eq!(available, Some(true));
    }
}
