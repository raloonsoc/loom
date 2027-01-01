use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use loom_cache::LibraryStore;
use loom_domain::{Settings, StartView, Track};
use rune::{Env, Key, KeyEvent, KeyPlatform, Mods, Runtime};

use super::album_page::{TITLE_ID, track_id};
use super::command_palette::ALBUM_ROW_PREFIX;
use super::frame_cost::samples::Samples;
use super::library::AlbumLoad;
use super::playlist_page::TRACKS_LIST_ID;
use super::playlist_shelf::entry_id;
use super::sidebar::LibraryView;
use super::{Shell, Startup, app_with_executor};
use crate::fixtures::{
    FakeConnector, FakeLibrary, MemorySettings, TemporaryCovers, empty_copy, saved_server,
};
use crate::{KeptLibrary, ServerConnector, SettingsStore, ThreadExecutor};

#[cfg(test)]
mod tests;

type Failure = Box<dyn std::error::Error>;

const ALBUMS: usize = 10_000;
const ROUNDS: usize = 5;
const ANSWER_TIMES: [Duration; 3] = [
    Duration::ZERO,
    Duration::from_millis(50),
    Duration::from_millis(200),
];
const WINDOW: (f32, f32) = (1440.0, 900.0);
const PAUSE: Duration = Duration::from_millis(1);
const LONGEST_WAIT: Duration = Duration::from_secs(30);
const MILLISECONDS: f64 = 1000.0;
const HOME_KEY: &str = "home-featured-play";
const GRID_KEY: &str = "album-grid";
const ALBUM: &str = "album-3";
const ALBUM_NEVER_OPENED: &str = "album-7";
const PLAYLIST: usize = 0;
const QUERY: [&str; 4] = ["j", "o", "n", "i"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    OpenLoom,
    ShowCovers,
    LoadAlbums,
    OpenLoomAgain,
    ShowCoversAgain,
    LoadAlbumsAgain,
    AlbumNeverOpened,
    AlbumName,
    AlbumSongs,
    ReturnToAlbums,
    AlbumNameAgain,
    AlbumSongsAgain,
    Playlist,
    PlaylistAgain,
    Search,
}

impl Action {
    const ALL: [Self; 15] = [
        Self::OpenLoom,
        Self::ShowCovers,
        Self::LoadAlbums,
        Self::OpenLoomAgain,
        Self::ShowCoversAgain,
        Self::LoadAlbumsAgain,
        Self::AlbumNeverOpened,
        Self::AlbumName,
        Self::AlbumSongs,
        Self::ReturnToAlbums,
        Self::AlbumNameAgain,
        Self::AlbumSongsAgain,
        Self::Playlist,
        Self::PlaylistAgain,
        Self::Search,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::OpenLoom => "Open Loom, until Listen now",
            Self::ShowCovers => "Open Loom, until its covers",
            Self::LoadAlbums => "Open Loom, until every album",
            Self::OpenLoomAgain => "Open Loom again, until Listen now",
            Self::ShowCoversAgain => "Open Loom again, until its covers",
            Self::LoadAlbumsAgain => "Open Loom again, until every album",
            Self::AlbumNeverOpened => "Open Loom again and an album never opened, until its songs",
            Self::AlbumName => "Open an album, until its name",
            Self::AlbumSongs => "Open an album, until its songs",
            Self::ReturnToAlbums => "Return to the albums",
            Self::AlbumNameAgain => "Open the same album again, until its name",
            Self::AlbumSongsAgain => "Open the same album again, until its songs",
            Self::Playlist => "Open a playlist",
            Self::PlaylistAgain => "Open the same playlist again",
            Self::Search => "Search, from the last letter",
        }
    }
}

struct Visit {
    runtime: Runtime<Shell>,
    last_frame: Instant,
    patience: Duration,
    copy: Arc<Mutex<LibraryStore>>,
    covers: TemporaryCovers,
    waits: Vec<(Action, Duration)>,
}

impl Visit {
    fn begin(library: FakeLibrary, patience: Duration) -> Result<Self, Failure> {
        let copy = empty_copy();
        let covers = TemporaryCovers::default();
        let began = Instant::now();
        let mut visit = Self {
            runtime: open_loom(library, &copy, &covers)?,
            last_frame: began,
            patience,
            copy,
            covers,
            waits: Vec::new(),
        };
        visit.wait_until_open(
            began,
            Action::OpenLoom,
            Action::ShowCovers,
            Action::LoadAlbums,
        )?;
        Ok(visit)
    }

    fn open_again(&mut self, library: FakeLibrary) -> Result<(), Failure> {
        let songs: Vec<Arc<Track>> = library.every_song().iter().cloned().map(Arc::new).collect();
        KeptLibrary::new(Arc::clone(&self.copy), saved_server()?.id).keep_songs(None, &songs);
        let began = Instant::now();
        self.runtime = open_loom(library, &self.copy, &self.covers)?;
        self.last_frame = began;
        self.wait_until_open(
            began,
            Action::OpenLoomAgain,
            Action::ShowCoversAgain,
            Action::LoadAlbumsAgain,
        )?;
        self.return_to_albums(None)?;
        let began = self.click(ALBUM_NEVER_OPENED)?;
        self.wait(Action::AlbumNeverOpened, began, |runtime| {
            shows(runtime, &track_id(0))
        })
    }

    fn wait_until_open(
        &mut self,
        began: Instant,
        listen_now: Action,
        covers: Action,
        albums: Action,
    ) -> Result<(), Failure> {
        self.wait(listen_now, began, |runtime| shows(runtime, HOME_KEY))?;
        self.wait(covers, began, has_every_cover)?;
        self.wait(albums, began, has_every_album)
    }

    fn walk(&mut self) -> Result<(), Failure> {
        self.return_to_albums(None)?;
        self.open_album(Action::AlbumName, Action::AlbumSongs)?;
        self.return_to_albums(Some(Action::ReturnToAlbums))?;
        self.open_album(Action::AlbumNameAgain, Action::AlbumSongsAgain)?;
        self.open_playlist(Action::Playlist)?;
        self.return_to_albums(None)?;
        self.open_playlist(Action::PlaylistAgain)?;
        self.search()
    }

    fn return_to_albums(&mut self, action: Option<Action>) -> Result<(), Failure> {
        let began = self.click(LibraryView::Albums.entry_id())?;
        let waited = self.until(began, |runtime| shows(runtime, GRID_KEY))?;
        self.waits.extend(action.map(|action| (action, waited)));
        Ok(())
    }

    fn open_album(&mut self, name: Action, songs: Action) -> Result<(), Failure> {
        let began = self.click(ALBUM)?;
        self.wait(name, began, |runtime| shows(runtime, TITLE_ID))?;
        self.wait(songs, began, |runtime| shows(runtime, &track_id(0)))
    }

    fn open_playlist(&mut self, action: Action) -> Result<(), Failure> {
        let began = self.click(&entry_id(PLAYLIST))?;
        self.wait(action, began, |runtime| {
            shows(runtime, &format!("{TRACKS_LIST_ID}-0"))
        })
    }

    fn search(&mut self) -> Result<(), Failure> {
        self.press(Key::Command('k'), Mods::CMD);
        let mut began = Instant::now();
        for letter in QUERY {
            began = Instant::now();
            self.press(Key::Text(letter.to_owned()), Mods::NONE);
        }
        self.wait(Action::Search, began, |runtime| {
            shows(runtime, &format!("{ALBUM_ROW_PREFIX}-0"))
        })
    }

    fn click(&mut self, key: &str) -> Result<Instant, Failure> {
        let began = Instant::now();
        self.runtime
            .try_click(key)
            .map_err(|error| format!("{key} cannot be clicked: {error:?}"))?;
        Ok(began)
    }

    fn press(&mut self, key: Key, mods: Mods) {
        self.runtime.key(KeyEvent { key, mods });
        self.draw();
    }

    fn wait(
        &mut self,
        action: Action,
        began: Instant,
        is_there: impl Fn(&Runtime<Shell>) -> bool,
    ) -> Result<(), Failure> {
        let waited = self
            .until(began, is_there)
            .map_err(|error| format!("{}: {error}", action.name()))?;
        self.waits.push((action, waited));
        Ok(())
    }

    fn until(
        &mut self,
        began: Instant,
        is_there: impl Fn(&Runtime<Shell>) -> bool,
    ) -> Result<Duration, Failure> {
        loop {
            self.draw();
            if is_there(&self.runtime) {
                return Ok(began.elapsed());
            }
            if began.elapsed() > self.patience {
                return Err("it never appeared".into());
            }
            thread::sleep(PAUSE);
        }
    }

    fn draw(&mut self) {
        let now = Instant::now();
        let passed = now.saturating_duration_since(self.last_frame);
        self.last_frame = now;
        self.runtime.frame(passed.as_secs_f64());
    }

    fn waited(&self, action: Action) -> Option<Duration> {
        self.waits
            .iter()
            .find(|(measured, _)| *measured == action)
            .map(|(_, waited)| *waited)
    }
}

fn open_loom(
    library: FakeLibrary,
    copy: &Arc<Mutex<LibraryStore>>,
    covers: &TemporaryCovers,
) -> Result<Runtime<Shell>, Failure> {
    let connector = FakeConnector::with_library(library)
        .with_copy(Arc::clone(copy))
        .with_artwork(covers.open());
    let startup = Startup {
        saved_server: Some(saved_server()?),
        settings: Settings {
            start_view: StartView::Home,
            ..Settings::default()
        },
        output_device: None,
        updater: None,
        media: None,
    };
    let app = app_with_executor(
        startup,
        Arc::new(connector) as Arc<dyn ServerConnector>,
        Arc::new(MemorySettings::default()) as Arc<dyn SettingsStore>,
        Arc::new(ThreadExecutor),
    );
    let mut runtime = app.headless_runtime(WINDOW, Env::default());
    runtime.set_key_platform(KeyPlatform::Mac);
    Ok(runtime)
}

fn shows(runtime: &Runtime<Shell>, key: &str) -> bool {
    runtime.presented(key).is_some()
}

fn has_every_cover(runtime: &Runtime<Shell>) -> bool {
    runtime
        .state
        .browser()
        .is_some_and(|browser| browser.covers.has_every_shown_cover())
}

fn has_every_album(runtime: &Runtime<Shell>) -> bool {
    runtime
        .state
        .browser()
        .and_then(|browser| browser.view_page(LibraryView::Albums))
        .and_then(|page| page.albums.as_ref())
        .is_some_and(|albums| albums.load == AlbumLoad::Complete)
}

fn large_library(answer_time: Duration) -> FakeLibrary {
    FakeLibrary::with_albums(ALBUMS)
        .with_long_pages()
        .with_capture_covers()
        .with_listed_songs()
        .with_playlist_covers()
        .with_answer_time(answer_time)
}

fn report(out: &mut impl Write, columns: &[Vec<Visit>]) -> io::Result<()> {
    write!(out, "\n| Wait, in ms |")?;
    for answer_time in ANSWER_TIMES {
        write!(out, " Server in {} ms |", answer_time.as_millis())?;
    }
    writeln!(out, "\n|---|{}", "---|".repeat(ANSWER_TIMES.len()))?;
    for action in Action::ALL {
        write!(out, "| {} |", action.name())?;
        for visits in columns {
            let mut samples = Samples::default();
            for waited in visits.iter().filter_map(|visit| visit.waited(action)) {
                samples.push(waited.as_secs_f64() * MILLISECONDS);
            }
            write!(out, " {:.0} |", samples.median())?;
        }
        writeln!(out)?;
    }
    Ok(())
}

#[test]
#[ignore = "takes a minute and its result depends on the computer, run it with `just wait-times`"]
fn print_how_long_people_wait() -> Result<(), Failure> {
    let mut columns = Vec::new();
    for answer_time in ANSWER_TIMES {
        let mut visits = Vec::new();
        for _ in 0..ROUNDS {
            let mut visit = Visit::begin(large_library(answer_time), LONGEST_WAIT)?;
            visit.walk()?;
            visit.open_again(large_library(answer_time))?;
            visits.push(visit);
        }
        columns.push(visits);
    }
    report(&mut io::stderr().lock(), &columns)?;
    Ok(())
}
