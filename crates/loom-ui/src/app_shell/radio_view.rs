use std::sync::Arc;

use gpui_kit::{
    AnyElement, AppContext, Context, ElementId, Entity, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, ScrollHandle, SharedString, StatefulInteractiveElement,
    Styled, Task, TestSupportExt, Window, div, px, svg,
};
use loom_domain::{RadioStation, Track};
use loom_subsonic::SubsonicError;

use super::page_section::render_status;
use super::player_bar::PlayerBar;
use crate::assets::IconName;
use crate::music_library::MusicLibrary;
use crate::theme::palette;

const PAGE_ID: &str = "radio-page";
const STATION_ROW_PREFIX: &str = "radio-station";
const TITLE: &str = "Radio";
const LOADING_LABEL: &str = "Loading stations…";
const FAILED_LABEL: &str = "Couldn't load the radio stations.";
const EMPTY_LABEL: &str = "No radio stations yet. Add them in your server's web interface.";
const STATION_NOUNS: (&str, &str) = ("station", "stations");

const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const SECTION_GAP: f32 = 32.0;
const HEADER_GAP: f32 = 4.0;
const TITLE_SIZE: f32 = 32.0;
const SUBTITLE_SIZE: f32 = 14.0;
const ROW_HEIGHT: f32 = 52.0;
const ROW_PADDING_X: f32 = 12.0;
const ROW_GAP: f32 = 12.0;
const ROW_RADIUS: f32 = 8.0;
const NAME_SIZE: f32 = 14.0;
const DETAIL_SIZE: f32 = 12.0;
const ICON_BOX: f32 = 32.0;
const ICON_RADIUS: f32 = 8.0;
const ICON_SIZE: f32 = 16.0;

pub(super) fn station_row_id(index: usize) -> ElementId {
    (STATION_ROW_PREFIX, index).into()
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum StationLoad {
    Loading,
    Ready(Vec<RadioStation>),
    Failed,
}

pub(super) struct RadioView {
    scroll: ScrollHandle,
    library: Arc<dyn MusicLibrary>,
    player: Option<Entity<PlayerBar>>,
    state: StationLoad,
    available: bool,
    loading: Option<Task<()>>,
}

impl RadioView {
    pub(super) fn new(
        library: Arc<dyn MusicLibrary>,
        player: Option<Entity<PlayerBar>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self {
            scroll: ScrollHandle::new(),
            library,
            player,
            state: StationLoad::Loading,
            available: false,
            loading: None,
        };
        view.reload(cx);
        view
    }

    pub(super) const fn available(&self) -> bool {
        self.available
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        let library = Arc::clone(&self.library);
        self.loading = Some(cx.spawn(async move |view, cx| {
            let result = cx
                .background_spawn(async move { library.radio_stations() })
                .await;
            if view
                .update(cx, |view, cx| view.finish_loading(result, cx))
                .is_err()
            {
                tracing::debug!("the radio view closed before its stations loaded");
            }
        }));
    }

    fn finish_loading(
        &mut self,
        result: Result<Vec<RadioStation>, SubsonicError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(stations) => {
                self.available = true;
                self.state = StationLoad::Ready(stations);
            }
            Err(error) => {
                tracing::debug!(%error, "the server does not list radio stations");
                if !matches!(self.state, StationLoad::Ready(_)) {
                    self.state = StationLoad::Failed;
                }
            }
        }
        cx.notify();
    }

    fn play(&self, index: usize, cx: &mut Context<Self>) {
        let StationLoad::Ready(stations) = &self.state else {
            return;
        };
        let Some(station) = stations.get(index) else {
            return;
        };
        let Some(player) = &self.player else {
            tracing::warn!("playback is unavailable");
            return;
        };
        let track = match Track::try_from(station) {
            Ok(track) => track,
            Err(error) => {
                tracing::warn!(%error, "could not play the radio station");
                return;
            }
        };
        player.update(cx, |player, _| player.play(vec![track], 0));
    }

    #[cfg(test)]
    pub(super) fn station_names(&self) -> Option<Vec<String>> {
        match &self.state {
            StationLoad::Ready(stations) => Some(
                stations
                    .iter()
                    .map(|station| station.name.clone())
                    .collect(),
            ),
            StationLoad::Loading | StationLoad::Failed => None,
        }
    }

    fn subtitle(&self) -> String {
        let StationLoad::Ready(stations) = &self.state else {
            return String::new();
        };
        let (singular, plural) = STATION_NOUNS;
        match stations.len() {
            0 => String::new(),
            1 => format!("1 {singular}"),
            count => format!("{count} {plural}"),
        }
    }

    fn render_stations(&self, cx: &Context<Self>) -> AnyElement {
        let stations = match &self.state {
            StationLoad::Loading => return render_status(LOADING_LABEL, cx),
            StationLoad::Failed => return render_status(FAILED_LABEL, cx),
            StationLoad::Ready(stations) if stations.is_empty() => {
                return render_status(EMPTY_LABEL, cx);
            }
            StationLoad::Ready(stations) => stations,
        };
        div()
            .flex()
            .flex_col()
            .children(
                stations
                    .iter()
                    .enumerate()
                    .map(|(index, station)| render_station(index, station, cx)),
            )
            .into_any_element()
    }
}

fn render_station(index: usize, station: &RadioStation, cx: &Context<RadioView>) -> AnyElement {
    let theme = palette(cx);
    let detail: SharedString = station
        .homepage
        .clone()
        .unwrap_or_else(|| station.stream_url.as_str().to_owned())
        .into();
    div()
        .id(station_row_id(index))
        .test_support()
        .h(px(ROW_HEIGHT))
        .px(px(ROW_PADDING_X))
        .flex()
        .items_center()
        .gap(px(ROW_GAP))
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .hover(move |style| style.bg(theme.hover_background))
        .on_click(cx.listener(move |view, _, _, cx| view.play(index, cx)))
        .child(
            div()
                .size(px(ICON_BOX))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(ICON_RADIUS))
                .bg(theme.icon_surface)
                .child(
                    svg()
                        .path(IconName::Radio.path())
                        .size(px(ICON_SIZE))
                        .text_color(theme.text),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .text_size(px(NAME_SIZE))
                        .child(station.name.clone()),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(DETAIL_SIZE))
                        .text_color(theme.muted_text)
                        .child(detail),
                ),
        )
        .into_any_element()
}

impl Render for RadioView {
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
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(HEADER_GAP))
                    .child(
                        div()
                            .text_size(px(TITLE_SIZE))
                            .font_weight(FontWeight::BOLD)
                            .child(TITLE),
                    )
                    .child(
                        div()
                            .text_size(px(SUBTITLE_SIZE))
                            .text_color(palette(cx).muted_text)
                            .child(self.subtitle()),
                    ),
            )
            .child(self.render_stations(cx))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, Entity, TestAppContext};
    use loom_audio::Command;
    use loom_domain::{
        MediaControlRequest, PlaybackEvent, PlaybackQueue, PlaybackState, StationUrl, TrackOrigin,
    };

    use super::station_row_id;
    use crate::app_shell::Screen;
    use crate::app_shell::library::LibraryContent;
    use crate::app_shell::player_bar::PlayerBar;
    use crate::app_shell::player_bar::tests::deliver;
    use crate::app_shell::sidebar::LibraryView;
    use crate::app_shell::test_support::{
        FakeConnector, FakeLibrary, OpenedAlbum, PLS_STATION, PLS_STATION_URL, click, open_shell,
        saved_server,
    };

    const PLS_STATION_INDEX: usize = 0;
    const SYSTEM_SEEK: Duration = Duration::from_secs(30);
    const LIVE_LABEL: &str = "LIVE";

    fn open(cx: &mut TestAppContext, library: FakeLibrary) -> Option<OpenedAlbum> {
        let connector = Arc::new(FakeConnector::with_library(library));
        let server = saved_server().ok()?;
        let (window, shell) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
        cx.run_until_parked();
        Some(OpenedAlbum {
            window,
            shell,
            connector,
        })
    }

    fn player_bar(opened: &OpenedAlbum, cx: &TestAppContext) -> Option<Entity<PlayerBar>> {
        cx.read(|cx| match &opened.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser.player_bar.clone(),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }

    fn played_queue(opened: &OpenedAlbum) -> Option<PlaybackQueue> {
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

    fn play_pls_station(cx: &mut TestAppContext, opened: &OpenedAlbum) {
        assert!(click(cx, opened.window, LibraryView::Radio.entry_id()).is_some());
        assert!(click(cx, opened.window, station_row_id(PLS_STATION_INDEX)).is_some());
        let started =
            played_queue(opened).and_then(|queue| queue.current().map(|track| track.id.clone()));
        assert!(started.is_some(), "the station is queued");
        let Some(track) = started else { return };
        deliver(
            opened,
            cx,
            vec![
                PlaybackEvent::TrackStarted(track),
                PlaybackEvent::StateChanged(PlaybackState::Playing),
            ],
        );
    }

    #[gpui::test]
    fn lists_the_servers_stations(cx: &mut TestAppContext) {
        let opened = open(cx, FakeLibrary::default());
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, LibraryView::Radio.entry_id()).is_some());

        let names = cx.read(|cx| match &opened.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser.extras.radio.read(cx).station_names(),
            Screen::Library { .. } | Screen::Connect(_) => None,
        });
        assert_eq!(
            names.and_then(|names| names.first().cloned()),
            Some(PLS_STATION.to_owned())
        );
    }

    #[gpui::test]
    fn playing_a_station_queues_its_playlist_url_as_a_live_track(cx: &mut TestAppContext) {
        let opened = open(cx, FakeLibrary::default());
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        play_pls_station(cx, &opened);

        let queued = played_queue(&opened);
        let current = queued.as_ref().and_then(PlaybackQueue::current);
        assert_eq!(current.map(|track| track.title.as_str()), Some(PLS_STATION));
        assert_eq!(
            current.map(|track| track.origin.clone()),
            StationUrl::try_from(PLS_STATION_URL)
                .ok()
                .map(TrackOrigin::Radio)
        );
        assert_eq!(queued.map(|queue| queue.upcoming().count()), Some(0));
    }

    #[gpui::test]
    fn a_playing_station_shows_live_and_cannot_be_sought(cx: &mut TestAppContext) {
        let opened = open(cx, FakeLibrary::default());
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        play_pls_station(cx, &opened);
        let bar = player_bar(&opened, cx);
        assert!(bar.is_some(), "the player bar is shown");
        let Some(bar) = bar else { return };

        let label = cx.read(|cx| bar.read(cx).total_label());
        assert_eq!(label.as_ref(), LIVE_LABEL);

        let commands_before = opened.connector.player.commands().len();
        let handled = cx.update_window(opened.window, |_, window, cx| {
            bar.update(cx, |bar, cx| {
                bar.handle_media_request(MediaControlRequest::SeekTo(SYSTEM_SEEK), window, cx);
            });
        });
        assert!(handled.is_ok(), "the window is open");
        let sought = opened
            .connector
            .player
            .commands()
            .into_iter()
            .skip(commands_before)
            .any(|command| matches!(command, Command::Seek(_)));
        assert!(!sought, "a live station ignores seek requests");
    }

    #[gpui::test]
    fn a_server_without_radio_hides_the_entry(cx: &mut TestAppContext) {
        let opened = open(cx, FakeLibrary::without_radio());
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        let shown = cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(LibraryView::Radio.entry_id()).is_some()
        });

        assert_eq!(shown.ok(), Some(false));
    }
}
