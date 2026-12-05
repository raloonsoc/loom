use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, AppContext, Context, Entity, EventEmitter, FontFeatures, FontWeight,
    InteractiveElement, IntoElement, ObjectFit, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, StyledImage, Subscription, Task, TestSupportExt, Window,
    div, img, px, svg,
};
use loom_audio::Command;
use loom_domain::{AlbumDetail, AlbumId, CoverArtId, PlaybackQueue, Track};

use super::cover_cache::CoverCache;
use crate::assets::IconName;
use crate::music_library::MusicLibrary;
use crate::playback::PlaybackControl;
use crate::theme::palette;

const BACK_ID: &str = "album-back";
const PLAY_ID: &str = "album-play";
const TRACK_ID_PREFIX: &str = "album-track";
const BREADCRUMB_ROOT: &str = "Albums";
const BREADCRUMB_SEPARATOR: &str = "/";
const EYEBROW: &str = "ALBUM";
const PLAY_LABEL: &str = "Play";
const LOADING_LABEL: &str = "Loading album…";
const FAILED_LABEL: &str = "Couldn't load this album from the server.";
const NUMBER_HEADER: &str = "#";
const TITLE_HEADER: &str = "TITLE";
const SUMMARY_SEPARATOR: &str = " · ";
const SONG_SINGULAR: &str = "song";
const SONG_PLURAL: &str = "songs";
const MINUTES_SUFFIX: &str = "min";
const TABULAR_FIGURES: &str = "tnum";
const SECONDS_PER_MINUTE: u64 = 60;

const PAGE_PADDING: f32 = 40.0;
const BREADCRUMB_SIZE: f32 = 14.0;
const BREADCRUMB_GAP: f32 = 8.0;
const BREADCRUMB_BOTTOM: f32 = 28.0;
const HEADER_GAP: f32 = 28.0;
const HEADER_BOTTOM: f32 = 32.0;
const COVER_SIZE: f32 = 196.0;
const COVER_RADIUS: f32 = 10.0;
const PLACEHOLDER_ICON_SIZE: f32 = 40.0;
const EYEBROW_SIZE: f32 = 11.0;
const TITLE_SIZE: f32 = 40.0;
const SUMMARY_SIZE: f32 = 15.0;
const INFO_GAP: f32 = 8.0;
const ACTIONS_TOP: f32 = 12.0;
const ROW_HEIGHT: f32 = 42.0;
const ROW_PADDING_X: f32 = 16.0;
const ROW_RADIUS: f32 = 8.0;
const NUMBER_WIDTH: f32 = 32.0;
const ROW_TEXT_SIZE: f32 = 14.0;
const HEADER_TEXT_SIZE: f32 = 11.0;

pub(super) struct CloseAlbum;

struct TrackRow {
    number: SharedString,
    title: SharedString,
    duration: SharedString,
}

struct LoadedAlbum {
    title: SharedString,
    summary: SharedString,
    cover_art: Option<CoverArtId>,
    tracks: Vec<Track>,
    rows: Vec<TrackRow>,
}

impl From<AlbumDetail> for LoadedAlbum {
    fn from(detail: AlbumDetail) -> Self {
        let rows = detail
            .tracks
            .iter()
            .enumerate()
            .map(|(index, track)| TrackRow {
                number: track
                    .track_number
                    .map_or_else(|| (index + 1).to_string(), |number| number.to_string())
                    .into(),
                title: track.title.clone().into(),
                duration: track
                    .duration
                    .map_or_else(String::new, format_duration)
                    .into(),
            })
            .collect();

        Self {
            title: detail.album.name.clone().into(),
            summary: summary(&detail).into(),
            cover_art: detail.album.cover_art,
            tracks: detail.tracks,
            rows,
        }
    }
}

enum AlbumState {
    Loading,
    Ready(LoadedAlbum),
    Failed,
}

pub(super) struct AlbumPage {
    state: AlbumState,
    covers: Entity<CoverCache>,
    player: Option<Arc<dyn PlaybackControl>>,
    tabular: FontFeatures,
    _loading: Task<()>,
    _covers_changed: Subscription,
}

impl EventEmitter<CloseAlbum> for AlbumPage {}

pub(super) fn track_id(index: usize) -> (&'static str, usize) {
    (TRACK_ID_PREFIX, index)
}

impl AlbumPage {
    pub(super) fn new(
        id: AlbumId,
        library: Arc<dyn MusicLibrary>,
        covers: Entity<CoverCache>,
        player: Option<Arc<dyn PlaybackControl>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let loading = cx.spawn(async move |page, cx| {
            let result = cx.background_spawn(async move { library.album(&id) }).await;
            let state = match result {
                Ok(detail) => AlbumState::Ready(detail.into()),
                Err(error) => {
                    tracing::warn!(%error, "could not load the album");
                    AlbumState::Failed
                }
            };
            if page
                .update(cx, |page, cx| {
                    page.state = state;
                    cx.notify();
                })
                .is_err()
            {
                tracing::debug!("the album page closed before the album loaded");
            }
        });
        let covers_changed = cx.observe(&covers, |_, _, cx| cx.notify());

        Self {
            state: AlbumState::Loading,
            covers,
            player,
            tabular: FontFeatures(Arc::new(vec![(TABULAR_FIGURES.into(), 1)])),
            _loading: loading,
            _covers_changed: covers_changed,
        }
    }

    #[cfg(test)]
    pub(super) fn track_count(&self) -> usize {
        match &self.state {
            AlbumState::Ready(album) => album.tracks.len(),
            AlbumState::Loading | AlbumState::Failed => 0,
        }
    }

    fn play_from(&self, index: usize) {
        let AlbumState::Ready(album) = &self.state else {
            return;
        };
        let Some(player) = &self.player else {
            tracing::warn!("playback is unavailable");
            return;
        };
        let queue = match PlaybackQueue::new(album.tracks.clone(), index) {
            Ok(queue) => queue,
            Err(error) => {
                tracing::warn!(%error, "could not queue the album");
                return;
            }
        };
        if let Err(error) = player.send(Command::Play(queue)) {
            tracing::error!(%error, "could not start playback");
        }
    }

    fn render_breadcrumb(title: Option<SharedString>, cx: &Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(BREADCRUMB_GAP))
            .pb(px(BREADCRUMB_BOTTOM))
            .text_size(px(BREADCRUMB_SIZE))
            .child(
                div()
                    .id(BACK_ID)
                    .test_support()
                    .cursor_pointer()
                    .text_color(palette::muted_text())
                    .hover(|style| style.text_color(palette::text()))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(CloseAlbum)))
                    .child(BREADCRUMB_ROOT),
            )
            .when_some(title, |breadcrumb, title| {
                breadcrumb
                    .child(
                        div()
                            .text_color(palette::muted_text())
                            .child(BREADCRUMB_SEPARATOR),
                    )
                    .child(title)
            })
    }

    fn render_header(&self, album: &LoadedAlbum, cx: &mut Context<Self>) -> impl IntoElement {
        let cover = album
            .cover_art
            .as_ref()
            .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)));

        div()
            .flex()
            .items_end()
            .gap(px(HEADER_GAP))
            .pb(px(HEADER_BOTTOM))
            .child(
                div()
                    .size(px(COVER_SIZE))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(COVER_RADIUS))
                    .overflow_hidden()
                    .shadow_lg()
                    .bg(palette::icon_surface())
                    .child(match cover {
                        Some(image) => img(image)
                            .size_full()
                            .object_fit(ObjectFit::Cover)
                            .into_any_element(),
                        None => svg()
                            .path(IconName::Album.path())
                            .size(px(PLACEHOLDER_ICON_SIZE))
                            .text_color(palette::muted_text())
                            .into_any_element(),
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(INFO_GAP))
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(EYEBROW_SIZE))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(palette::muted_text())
                            .child(EYEBROW),
                    )
                    .child(
                        div()
                            .text_size(px(TITLE_SIZE))
                            .font_weight(FontWeight::BOLD)
                            .truncate()
                            .child(album.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(SUMMARY_SIZE))
                            .text_color(palette::muted_text())
                            .child(album.summary.clone()),
                    )
                    .child(
                        div().pt(px(ACTIONS_TOP)).child(
                            Button::new(PLAY_ID)
                                .primary()
                                .icon(
                                    gpui_kit::component::Icon::empty().path(IconName::Play.path()),
                                )
                                .label(PLAY_LABEL)
                                .on_click(cx.listener(|page, _, _, _| page.play_from(0))),
                        ),
                    ),
            )
    }

    fn render_tracks(&self, album: &LoadedAlbum, cx: &Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(ROW_HEIGHT))
                    .px(px(ROW_PADDING_X))
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(palette::border())
                    .text_size(px(HEADER_TEXT_SIZE))
                    .text_color(palette::muted_text())
                    .child(div().w(px(NUMBER_WIDTH)).child(NUMBER_HEADER))
                    .child(div().flex_1().child(TITLE_HEADER)),
            )
            .children(album.rows.iter().enumerate().map(|(index, row)| {
                div()
                    .id(track_id(index))
                    .test_support()
                    .h(px(ROW_HEIGHT))
                    .px(px(ROW_PADDING_X))
                    .flex()
                    .items_center()
                    .rounded(px(ROW_RADIUS))
                    .text_size(px(ROW_TEXT_SIZE))
                    .cursor_pointer()
                    .hover(|style| style.bg(palette::hover_background()))
                    .on_click(cx.listener(move |page, _, _, _| page.play_from(index)))
                    .child(
                        div()
                            .w(px(NUMBER_WIDTH))
                            .text_color(palette::muted_text())
                            .font_features(self.tabular.clone())
                            .child(row.number.clone()),
                    )
                    .child(div().flex_1().truncate().child(row.title.clone()))
                    .child(
                        div()
                            .text_color(palette::muted_text())
                            .font_features(self.tabular.clone())
                            .child(row.duration.clone()),
                    )
            }))
    }

    fn render_status(message: &'static str) -> AnyElement {
        div()
            .text_size(px(SUMMARY_SIZE))
            .text_color(palette::muted_text())
            .child(message)
            .into_any_element()
    }
}

impl Render for AlbumPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, body): (Option<SharedString>, AnyElement) = match &self.state {
            AlbumState::Loading => (None, Self::render_status(LOADING_LABEL)),
            AlbumState::Failed => (None, Self::render_status(FAILED_LABEL)),
            AlbumState::Ready(album) => (
                Some(album.title.clone()),
                div()
                    .flex()
                    .flex_col()
                    .child(self.render_header(album, cx))
                    .child(self.render_tracks(album, cx))
                    .into_any_element(),
            ),
        };

        div()
            .id("album-page")
            .size_full()
            .overflow_y_scroll()
            .p(px(PAGE_PADDING))
            .bg(palette::surface())
            .child(Self::render_breadcrumb(title, cx))
            .child(body)
    }
}

fn format_duration(duration: Duration) -> String {
    let seconds = duration.as_secs();
    format!(
        "{}:{:02}",
        seconds / SECONDS_PER_MINUTE,
        seconds % SECONDS_PER_MINUTE
    )
}

fn summary(detail: &AlbumDetail) -> String {
    let songs = detail.tracks.len();
    let noun = if songs == 1 {
        SONG_SINGULAR
    } else {
        SONG_PLURAL
    };
    let minutes = detail
        .tracks
        .iter()
        .filter_map(|track| track.duration)
        .sum::<Duration>()
        .as_secs()
        .div_ceil(SECONDS_PER_MINUTE);
    let counts = format!("{songs} {noun}, {minutes} {MINUTES_SUFFIX}");

    detail
        .album
        .artist
        .iter()
        .cloned()
        .chain(detail.album.year.map(|year| year.to_string()))
        .chain([counts])
        .collect::<Vec<_>>()
        .join(SUMMARY_SEPARATOR)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
    use loom_domain::AlbumId;

    use super::*;
    use crate::app_shell::album_grid::card_id;
    use crate::app_shell::library::LibraryContent;
    use crate::app_shell::test_support::{
        FakeConnector, FakeLibrary, TRACKS_PER_ALBUM, open_shell, saved_server,
    };
    use crate::app_shell::{AppShell, Screen};

    const FIRST_ALBUM: &str = "album-0";
    const THIRD_TRACK: usize = 2;

    struct OpenedAlbum {
        window: AnyWindowHandle,
        shell: Entity<AppShell>,
        connector: Arc<FakeConnector>,
    }

    fn open_first_album(cx: &mut TestAppContext) -> Option<OpenedAlbum> {
        let connector = Arc::new(FakeConnector::default());
        let server = saved_server().ok()?;
        let (window, shell) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
        cx.run_until_parked();
        click(cx, window, card_id(0))?;

        Some(OpenedAlbum {
            window,
            shell,
            connector,
        })
    }

    fn click(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        id: impl Into<gpui_kit::ElementId>,
    ) -> Option<()> {
        let id = id.into();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click(id, cx);
        })
        .ok()?;
        cx.run_until_parked();
        Some(())
    }

    fn album_page(shell: &Entity<AppShell>, cx: &TestAppContext) -> Option<Entity<AlbumPage>> {
        cx.read(|cx| match &shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser.album.as_ref().map(|(page, _)| page.clone()),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }

    fn expected_queue(start: usize) -> Option<PlaybackQueue> {
        let album = AlbumId::try_from(FIRST_ALBUM).ok()?;
        let tracks = FakeLibrary::tracks(&album).ok()?;
        PlaybackQueue::new(tracks, start).ok()
    }

    #[gpui::test]
    fn opens_an_album_with_its_tracks_from_the_grid(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        let tracks =
            album_page(&opened.shell, cx).map(|page| cx.read(|cx| page.read(cx).track_count()));

        assert_eq!(tracks, Some(TRACKS_PER_ALBUM));
    }

    #[gpui::test]
    fn activating_the_third_track_queues_the_whole_album_from_it(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, track_id(THIRD_TRACK)).is_some());

        let expected = expected_queue(THIRD_TRACK);
        assert!(expected.is_some(), "the expected queue is valid");
        assert_eq!(
            opened.connector.player.commands(),
            expected.map(Command::Play).into_iter().collect::<Vec<_>>()
        );
    }

    #[gpui::test]
    fn the_play_button_starts_the_album_from_its_first_track(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, PLAY_ID).is_some());

        assert_eq!(
            opened.connector.player.commands(),
            expected_queue(0)
                .map(Command::Play)
                .into_iter()
                .collect::<Vec<_>>()
        );
    }

    #[gpui::test]
    fn the_breadcrumb_returns_to_the_album_grid(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, BACK_ID).is_some());

        assert!(album_page(&opened.shell, cx).is_none());
    }
}
