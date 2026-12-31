use std::sync::Arc;

use loom_domain::{RadioStation, Track};
use loom_subsonic::SubsonicError;
use rune::{Cursor, El, ScrollSpec, Spring, Tx, col, icon, row, text};

use super::library::PageId;
use super::{PageScroll, Shell};
use crate::background::{Change, Task};
use crate::theme::gpui_text_style;
use crate::visual::fade_edges;
use crate::visual::hoverable;
use crate::{ActiveTheme, IconName, Palette, status_text};

const RADIO_PAGE_ID: &str = "radio-page";
const STATION_ROW_PREFIX: &str = "radio-station";
const TITLE: &str = "Radio";
const LOADING_LABEL: &str = "Loading stations…";
const FAILED_LABEL: &str = "Couldn't load the radio stations.";
const EMPTY_LABEL: &str = "No radio stations yet. Add them in your server's web interface.";
const STATION_NOUNS: (&str, &str) = ("station", "stations");
const RADIO_TASK: &str = "loom-radio-probe";

const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const SECTION_GAP: f32 = 32.0;
const HEADER_GAP: f32 = 4.0;
const TITLE_SIZE: f32 = 32.0;
const TITLE_WEIGHT: f32 = 700.0;
const SUBTITLE_SIZE: f32 = 14.0;
const TEXT_WEIGHT: f32 = 400.0;
const ROW_HEIGHT: f32 = 52.0;
const ROW_PADDING_X: f32 = 12.0;
const ROW_GAP: f32 = 12.0;
const ROW_RADIUS: f32 = 8.0;
const NAME_SIZE: f32 = 14.0;
const DETAIL_SIZE: f32 = 12.0;
const ICON_BOX: f32 = 32.0;
const ICON_RADIUS: f32 = 8.0;
const ICON_SIZE: f32 = 16.0;

pub(super) fn station_row_id(index: usize) -> String {
    format!("{STATION_ROW_PREFIX}-{index}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum StationLoad {
    Loading,
    Ready(Vec<RadioStation>),
    Failed,
}

pub(crate) struct RadioView {
    state: StationLoad,
    available: bool,
    loading: Option<Task>,
}

impl RadioView {
    pub(super) const fn new() -> Self {
        Self {
            state: StationLoad::Loading,
            available: false,
            loading: None,
        }
    }

    #[must_use]
    pub const fn available(&self) -> bool {
        self.available
    }

    fn stations(&self) -> Option<&[RadioStation]> {
        match &self.state {
            StationLoad::Ready(stations) => Some(stations),
            StationLoad::Loading | StationLoad::Failed => None,
        }
    }

    fn finish_loading(&mut self, result: Result<Vec<RadioStation>, SubsonicError>) {
        self.loading = None;
        match result {
            Ok(stations) => {
                self.available = true;
                self.state = StationLoad::Ready(stations);
            }
            Err(error) => {
                tracing::debug!(%error, "the server does not list radio stations");
                self.fail();
            }
        }
    }

    fn fail(&mut self) {
        if !matches!(self.state, StationLoad::Ready(_)) {
            self.state = StationLoad::Failed;
        }
    }

    #[cfg(test)]
    pub(super) fn station_names(&self) -> Option<Vec<String>> {
        self.stations().map(|stations| {
            stations
                .iter()
                .map(|station| station.name.clone())
                .collect()
        })
    }

    fn subtitle(&self) -> String {
        let Some(stations) = self.stations() else {
            return String::new();
        };
        let (singular, plural) = STATION_NOUNS;
        match stations.len() {
            0 => String::new(),
            1 => format!("1 {singular}"),
            count => format!("{count} {plural}"),
        }
    }
}

impl Default for RadioView {
    fn default() -> Self {
        Self::new()
    }
}

impl Shell {
    pub(super) fn reload_radio(&mut self) {
        let Some(owner) = self.browser().map(|browser| browser.id) else {
            return;
        };
        self.load_radio(owner);
    }

    fn load_radio(&mut self, owner: PageId) {
        let Some(library) = self
            .browser_owned(owner)
            .map(|browser| Arc::clone(&browser.library))
        else {
            return;
        };
        let background = self.background.clone();
        let scheduled = background.run(
            RADIO_TASK,
            move || library.radio_stations(),
            move |shell, result, _| shell.finish_radio(owner, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.extras.radio.loading = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not check radio stations");
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.extras.radio.loading = None;
                    browser.extras.radio.fail();
                }
            }
        }
    }

    fn finish_radio(
        &mut self,
        owner: PageId,
        result: Result<Vec<RadioStation>, SubsonicError>,
    ) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        browser.extras.radio.finish_loading(result);
        Change::Visible
    }

    fn play_radio_station(&mut self, index: usize) {
        let Some(station) = self
            .browser()
            .and_then(|browser| browser.extras.radio.stations()?.get(index).cloned())
        else {
            return;
        };
        let track = match Track::try_from(&station) {
            Ok(track) => track,
            Err(error) => {
                tracing::warn!(%error, "could not play the radio station");
                return;
            }
        };
        self.play_tracks(vec![track], 0);
    }
}

pub(super) fn render(shell: &Shell, scroll: &PageScroll, theme: &ActiveTheme, scale: f32) -> El {
    let Some(view) = shell.browser().map(|browser| &browser.extras.radio) else {
        return rune::el();
    };
    let palette = &theme.palette;
    let header = col()
        .w_full()
        .gap(HEADER_GAP)
        .child(
            text(TITLE)
                .w_full()
                .wrap()
                .font(gpui_text_style(TITLE_SIZE, TITLE_WEIGHT, scale))
                .color(palette.text.into()),
        )
        .child(
            text(view.subtitle())
                .w_full()
                .wrap()
                .font(gpui_text_style(SUBTITLE_SIZE, TEXT_WEIGHT, scale))
                .color(palette.muted_text.into()),
        );
    let content = col()
        .key(RADIO_PAGE_ID)
        .w_full()
        .padding(PAGE_PADDING)
        .pb(PAGE_BOTTOM_PADDING)
        .gap(SECTION_GAP)
        .child(header)
        .child(render_stations(view, palette, scale));
    let viewport = fade_edges(
        palette,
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

fn render_stations(view: &RadioView, palette: &Palette, scale: f32) -> El {
    let stations = match &view.state {
        StationLoad::Loading => return status_text(LOADING_LABEL, palette, scale),
        StationLoad::Failed => return status_text(FAILED_LABEL, palette, scale),
        StationLoad::Ready(stations) if stations.is_empty() => {
            return status_text(EMPTY_LABEL, palette, scale);
        }
        StationLoad::Ready(stations) => stations,
    };
    col().w_full().children(
        stations
            .iter()
            .enumerate()
            .map(|(index, station)| render_station(index, station, palette, scale)),
    )
}

fn render_station(index: usize, station: &RadioStation, palette: &Palette, scale: f32) -> El {
    let detail = station
        .homepage
        .clone()
        .unwrap_or_else(|| station.stream_url.as_str().to_owned());
    hoverable(row(), palette)
        .key(station_row_id(index))
        .w_full()
        .h(ROW_HEIGHT)
        .shrink_by(0.0)
        .px(ROW_PADDING_X)
        .items_center()
        .gap(ROW_GAP)
        .radius(ROW_RADIUS)
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .on_press(move |shell: &mut Shell, _: &mut Tx| shell.play_radio_station(index))
        .child(icon_box(palette))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(station.name.clone())
                        .truncate()
                        .font(gpui_text_style(NAME_SIZE, TEXT_WEIGHT, scale))
                        .color(palette.text.into()),
                )
                .child(
                    text(detail)
                        .truncate()
                        .font(gpui_text_style(DETAIL_SIZE, TEXT_WEIGHT, scale))
                        .color(palette.muted_text.into()),
                ),
        )
}

fn icon_box(palette: &Palette) -> El {
    col()
        .size(ICON_BOX, ICON_BOX)
        .shrink_by(0.0)
        .items_center()
        .justify_center()
        .radius(ICON_RADIUS)
        .fill(palette.icon_surface.into())
        .child(icon(IconName::Radio.icon(), ICON_SIZE).color(palette.text.into()))
}

#[cfg(test)]
mod tests;
