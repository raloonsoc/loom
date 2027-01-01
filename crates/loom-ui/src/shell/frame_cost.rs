use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use loom_domain::{
    AlbumId, ArtistId, LyricLine, Lyrics, LyricsOffset, PlaybackEvent, PlaybackState, PlaylistId,
    Settings, StartView, SyncedLyrics, Theme,
};
use rune::tooling::HeadlessStepper;
use rune::{App, Color, Cx, El, Runtime, Tx, el};

use super::player_bar::backdrop::BACKDROP_KEY;
use super::player_bar::{EVENT_POLL_INTERVAL, PanelTab};
use super::{Shell, Startup, app_with_view, view};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, MemorySettings, saved_server};
use crate::{Executor, ServerConnector, SettingsStore};

mod measure;
pub(super) mod samples;
#[cfg(test)]
mod tests;

type Failure = Box<dyn std::error::Error>;
type Render = fn(&Shell, &mut Cx<Shell>) -> El;

const ALBUMS: usize = 10_000;
const ALBUM: &str = "album-0";
const ARTIST: &str = "artist-0";
const PLAYLIST: &str = "playlist-0";
const TRACK_POSITION: Duration = Duration::from_secs(36);
const BAR_KEY: &str = "player-bar";
const LINES_KEY: &str = "lyrics-lines";
const LYRIC_LINES: u32 = 40;
const LYRIC_LINE_TIME: Duration = Duration::from_secs(4);
const LYRIC_LINE: &str = "A line as long as the ones people sing";
const LOADING_FRAMES: usize = 20;
const WHEEL_STEP: f32 = 12.0;
const REFERENCE_KEY: &str = "reference";
const REFERENCE_GRADIENTS: usize = 4;
const CONTROL_SHADE: f32 = 0.5;
const PAGE_ACROSS: f32 = 0.6;
const PAGE_DOWN: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Motion {
    Still,
    Scrolling,
    Playing,
}

#[derive(Clone, Copy)]
enum Page {
    Start,
    Album,
    Artist,
    Playlist,
    NowPlaying,
}

#[derive(Clone, Copy)]
struct Scene {
    name: &'static str,
    landmarks: [&'static str; 2],
    start: StartView,
    page: Page,
    motions: &'static [Motion],
    render: Render,
}

const BROWSED: &[Motion] = &[Motion::Still, Motion::Scrolling];

const LISTEN_NOW: Scene = Scene::new(
    "Listen now",
    "home-featured-play",
    StartView::Home,
    Page::Start,
);
const ALBUM_GRID: Scene = Scene::new("Albums", "album-grid", StartView::Albums, Page::Start);
const ALBUM_PAGE: Scene = Scene::new("Album", "album-page", StartView::Albums, Page::Album);
const ARTIST_PAGE: Scene = Scene::new("Artist", "artist-page", StartView::Albums, Page::Artist);
const PLAYLIST_PAGE: Scene = Scene::new(
    "Playlist",
    "playlist-play",
    StartView::Albums,
    Page::Playlist,
);
const NOW_PLAYING: Scene = Scene {
    landmarks: [BACKDROP_KEY, LINES_KEY],
    motions: &[Motion::Playing],
    ..Scene::new(
        "Now playing",
        BACKDROP_KEY,
        StartView::Albums,
        Page::NowPlaying,
    )
};

const CONTROL: Scene = Scene {
    render: view_under_a_gradient,
    ..Scene::new(
        "Album under a gradient (control)",
        "album-page",
        StartView::Albums,
        Page::Album,
    )
};

const REFERENCE: Scene = Scene {
    landmarks: [REFERENCE_KEY, REFERENCE_KEY],
    motions: &[Motion::Still],
    render: view_of_gradients,
    ..Scene::new(
        "Only gradients (reference)",
        REFERENCE_KEY,
        StartView::Albums,
        Page::Start,
    )
};

const SCENES: &[Scene] = &[
    REFERENCE,
    LISTEN_NOW,
    ALBUM_GRID,
    ALBUM_PAGE,
    ARTIST_PAGE,
    PLAYLIST_PAGE,
    NOW_PLAYING,
    CONTROL,
];

impl Scene {
    const fn new(name: &'static str, landmark: &'static str, start: StartView, page: Page) -> Self {
        Self {
            name,
            landmarks: [landmark, BAR_KEY],
            start,
            page,
            motions: BROWSED,
            render: view,
        }
    }

    fn stage(self) -> Result<Stage, Failure> {
        let connector = Arc::new(FakeConnector::with_library(library()));
        let executor = Arc::new(ManualExecutor::new());
        let startup = Startup {
            saved_server: Some(saved_server()?),
            settings: Settings {
                start_view: self.start,
                theme: Theme::Dark,
                ..Settings::default()
            },
            output_device: None,
            updater: None,
            media: None,
        };
        let app = app_with_view(
            startup,
            Arc::clone(&connector) as Arc<dyn ServerConnector>,
            Arc::new(MemorySettings::default()) as Arc<dyn SettingsStore>,
            Arc::clone(&executor) as Arc<dyn Executor>,
            self.render,
        );
        Ok(Stage {
            app,
            backstage: Backstage {
                scene: self,
                connector,
                executor,
                elapsed: Duration::ZERO,
            },
        })
    }
}

fn library() -> FakeLibrary {
    FakeLibrary::with_albums(ALBUMS)
        .with_long_pages()
        .with_full_size_covers()
        .with_song_lyrics(lyrics())
}

fn lyrics() -> Lyrics {
    let lines = (0..LYRIC_LINES)
        .map(|index| LyricLine::new(LYRIC_LINE_TIME * index, format!("{LYRIC_LINE} {index}")))
        .collect();
    Lyrics::Synced(SyncedLyrics::new(lines, LyricsOffset::default()))
}

struct Stage {
    app: App<Shell>,
    backstage: Backstage,
}

struct Backstage {
    scene: Scene,
    connector: Arc<FakeConnector>,
    executor: Arc<ManualExecutor>,
    elapsed: Duration,
}

trait Theatre {
    fn runtime(&mut self) -> &mut Runtime<Shell>;

    fn draw(&mut self, time: Duration) -> Result<(), Failure>;
}

impl Theatre for Runtime<Shell> {
    fn runtime(&mut self) -> &mut Runtime<Shell> {
        self
    }

    fn draw(&mut self, time: Duration) -> Result<(), Failure> {
        self.frame(time.as_secs_f64());
        Ok(())
    }
}

impl Theatre for HeadlessStepper<Shell> {
    fn runtime(&mut self) -> &mut Runtime<Shell> {
        self.runtime_mut()
    }

    fn draw(&mut self, time: Duration) -> Result<(), Failure> {
        self.step_by(time.as_secs_f64())?;
        Ok(())
    }
}

impl Backstage {
    fn open(&mut self, theatre: &mut impl Theatre) -> Result<(), Failure> {
        theatre.runtime().window_focus(true);
        self.load(theatre)?;
        let mut opened = Ok(());
        theatre.runtime().update(|shell, tx| {
            opened =
                play_album(shell, &self.connector).and_then(|()| self.scene.page.open(shell, tx));
        });
        opened?;
        self.load(theatre)?;
        for landmark in self.scene.landmarks {
            if theatre.runtime().presented(landmark).is_none() {
                return Err(format!("{} does not show {landmark}", self.scene.name).into());
            }
        }
        Ok(())
    }

    fn load(&mut self, theatre: &mut impl Theatre) -> Result<(), Failure> {
        for _ in 0..LOADING_FRAMES {
            self.pass(theatre.runtime(), EVENT_POLL_INTERVAL);
            theatre.draw(EVENT_POLL_INTERVAL)?;
        }
        Ok(())
    }

    fn pass(&mut self, runtime: &mut Runtime<Shell>, time: Duration) {
        self.elapsed += time;
        self.executor.advance(time);
        runtime.set_wall_time(UNIX_EPOCH + self.elapsed);
    }
}

fn view_under_a_gradient(shell: &Shell, cx: &mut Cx<Shell>) -> El {
    view(shell, cx).child(full_window_gradient(Color::BLACK))
}

fn view_of_gradients(_: &Shell, _: &mut Cx<Shell>) -> El {
    el().key(REFERENCE_KEY)
        .w_full()
        .h_full()
        .children((0..REFERENCE_GRADIENTS).map(|_| full_window_gradient(Color::WHITE)))
}

fn full_window_gradient(color: Color) -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .linear_gradient(
            FRAC_PI_2,
            [(0.0, color.alpha(CONTROL_SHADE)), (1.0, Color::TRANSPARENT)],
        )
}

fn scroll(runtime: &mut Runtime<Shell>, (width, height): (f32, f32), by: f32) {
    runtime.wheel(width * PAGE_ACROSS, height * PAGE_DOWN, by);
}

impl Page {
    fn open(self, shell: &mut Shell, tx: &mut Tx) -> Result<(), Failure> {
        match self {
            Self::Start => {}
            Self::Album => shell.open_album(AlbumId::try_from(ALBUM)?),
            Self::Artist => shell.open_artist(ArtistId::try_from(ARTIST)?),
            Self::Playlist => shell.open_playlist(PlaylistId::try_from(PLAYLIST)?, tx),
            Self::NowPlaying => {
                shell.open_sheet_at(tx.wall_time());
                shell.show_panel(PanelTab::Lyrics, tx);
            }
        }
        Ok(())
    }
}

fn play_album(shell: &mut Shell, connector: &FakeConnector) -> Result<(), Failure> {
    let tracks =
        crate::MusicLibrary::album(&*connector.library, &AlbumId::try_from(ALBUM)?)?.tracks;
    let queue: Vec<_> = tracks.iter().map(|track| track.id.clone()).collect();
    let (current, upcoming) = queue.split_first().ok_or("the album has no songs")?;
    shell.play_tracks(tracks, 0);
    connector.emit(PlaybackEvent::QueueChanged {
        current: Some(current.clone()),
        played: Vec::new(),
        upcoming: upcoming.to_vec(),
    });
    connector.emit(PlaybackEvent::TrackStarted(current.clone()));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    connector.emit(PlaybackEvent::Progress {
        position: TRACK_POSITION,
    });
    Ok(())
}
