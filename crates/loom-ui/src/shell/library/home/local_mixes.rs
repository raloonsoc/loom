use std::collections::HashSet;
use std::sync::Arc;
use std::time::SystemTime;

use jiff::civil::Date;
use loom_cache::CacheError;
use loom_domain::{DailyMix, DailySeed, LISTEN_RETENTION, Listen, MusicFolderId, Taste, Track};
use loom_subsonic::{MAX_PAGE_SIZE, Page as ListPage, SubsonicError};
use thiserror::Error;

use super::made_for_you::{Card, daily_card, on_repeat_card};
use crate::background::{Change, Task};
use crate::shell::Shell;
use crate::shell::library::PageId;
use crate::{ListeningHistory, MusicLibrary};

const CATALOG_PAGES: u32 = 40;
const LOCAL_MIXES_TASK: &str = "loom-home-local-mixes";

#[derive(Debug, Error)]
enum Unbuilt {
    #[error("the server did not list its songs")]
    Songs(#[from] SubsonicError),
    #[error("the listening history could not be read")]
    History(#[from] CacheError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Edition {
    day: Date,
    folder: Option<MusicFolderId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Outcome {
    #[default]
    Pending,
    Ready,
    Unavailable,
}

#[derive(Default)]
pub(super) struct LocalMixes {
    edition: Option<Edition>,
    outcome: Outcome,
    songs: Option<Arc<[Track]>>,
    pub(super) mixes: Vec<Card>,
    pub(super) on_repeat: Option<Card>,
    loading: Option<Task>,
}

#[derive(Debug, Clone, Copy)]
struct Moment {
    day_start: SystemTime,
    now: SystemTime,
    seed: DailySeed,
}

struct Built {
    songs: Option<Arc<[Track]>>,
    mixes: Vec<DailyMix>,
    on_repeat: Vec<Track>,
}

impl LocalMixes {
    pub(super) fn is_unavailable(&self) -> bool {
        self.outcome == Outcome::Unavailable
    }

    pub(super) fn is_ready(&self) -> bool {
        self.outcome == Outcome::Ready
    }

    fn open(&mut self, edition: Edition) -> bool {
        match &self.edition {
            Some(current) if *current == edition => return self.loading.is_none(),
            Some(current) if current.folder == edition.folder => {
                self.songs = None;
                self.loading = None;
            }
            _ => *self = Self::default(),
        }
        self.edition = Some(edition);
        true
    }

    fn finish(&mut self, built: Built) -> bool {
        self.loading = None;
        self.songs = built.songs;
        let mixes: Vec<Card> = built.mixes.into_iter().map(daily_card).collect();
        let on_repeat = on_repeat_card(built.on_repeat);
        let changed = mixes != self.mixes || on_repeat != self.on_repeat;
        self.outcome = if mixes.is_empty() {
            Outcome::Unavailable
        } else {
            Outcome::Ready
        };
        self.mixes = mixes;
        self.on_repeat = on_repeat;
        changed
    }
}

fn list_songs(library: &dyn MusicLibrary) -> Result<Vec<Track>, SubsonicError> {
    let mut songs = Vec::new();
    let mut listed = HashSet::new();
    let mut offset = 0;
    for _ in 0..CATALOG_PAGES {
        let Ok(page) = ListPage::new(MAX_PAGE_SIZE, offset) else {
            break;
        };
        let found = library.songs(page)?;
        offset += u32::try_from(found.len()).unwrap_or_default();
        let before = songs.len();
        songs.extend(
            found
                .into_iter()
                .filter(|song| listed.insert(song.id.clone())),
        );
        if songs.len() == before {
            break;
        }
    }
    Ok(songs)
}

fn catalog(library: &dyn MusicLibrary, with_starred: bool) -> Result<Vec<Track>, SubsonicError> {
    let mut songs = match list_songs(library) {
        Ok(songs) => songs,
        Err(error @ SubsonicError::Server { .. }) => {
            tracing::debug!(%error, "the server does not list its songs");
            return Ok(Vec::new());
        }
        Err(error) => return Err(error),
    };
    if with_starred && !songs.is_empty() {
        match library.starred() {
            Ok(starred) => songs.extend(starred.tracks),
            Err(error) => tracing::warn!(%error, "could not add the favorites to the mixes"),
        }
    }
    Ok(songs)
}

fn build(
    library: &dyn MusicLibrary,
    history: &dyn ListeningHistory,
    cached: Option<Arc<[Track]>>,
    with_starred: bool,
    moment: Moment,
) -> Result<Built, Unbuilt> {
    let songs: Arc<[Track]> = match cached {
        Some(songs) => songs,
        None => catalog(library, with_starred)?.into(),
    };
    if songs.is_empty() {
        return Ok(Built {
            songs: Some(songs),
            mixes: Vec::new(),
            on_repeat: Vec::new(),
        });
    }
    let earliest = moment
        .day_start
        .checked_sub(LISTEN_RETENTION)
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let listens = history.since(earliest)?;
    let before_today: Vec<Listen> = listens
        .iter()
        .filter(|listen| listen.started_at < moment.day_start)
        .cloned()
        .collect();
    let mixes = Taste::new(&songs, &before_today, moment.day_start).mixes(moment.seed);
    let on_repeat = Taste::new(&songs, &listens, moment.now).on_repeat();
    Ok(Built {
        songs: Some(songs),
        mixes,
        on_repeat,
    })
}

impl Shell {
    pub(super) fn start_local_mixes(&mut self, owner: PageId) {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return;
        };
        let today = &browser.home.today.now;
        let day = today.date();
        let now = SystemTime::try_from(today.timestamp()).unwrap_or_else(|_| SystemTime::now());
        let day_start = today
            .start_of_day()
            .ok()
            .and_then(|start| SystemTime::try_from(start.timestamp()).ok())
            .unwrap_or(now);
        let folder = browser.folders.chosen.clone();
        let with_starred = folder.is_none();
        if !browser.home.local.open(Edition { day, folder }) {
            return;
        }
        let cached = browser.home.local.songs.clone();
        let library = Arc::clone(&browser.library);
        let history = Arc::clone(&browser.history);
        let moment = Moment {
            day_start,
            now,
            seed: DailySeed::from(day),
        };
        let task = self.background.run(
            LOCAL_MIXES_TASK,
            move || {
                build(
                    library.as_ref(),
                    history.as_ref(),
                    cached,
                    with_starred,
                    moment,
                )
            },
            move |shell: &mut Shell, result, _tx| shell.finish_local_mixes(owner, result),
        );
        match task {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.home.local.loading = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule the daily mixes");
                self.finish_local_mixes(owner, Ok(Built::nothing()));
            }
        }
    }

    fn finish_local_mixes(&mut self, owner: PageId, result: Result<Built, Unbuilt>) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        let built = result.unwrap_or_else(|error| {
            tracing::warn!(%error, "could not build the daily mixes");
            Built::nothing()
        });
        browser.home.finish_local_mixes(built);
        self.start_fallback_mixes(owner);
        Change::Visible
    }
}

impl Built {
    fn nothing() -> Self {
        Self {
            songs: None,
            mixes: Vec::new(),
            on_repeat: Vec::new(),
        }
    }
}

impl super::Home {
    fn finish_local_mixes(&mut self, built: Built) {
        if self.local.finish(built) {
            self.bump_cover(super::made_for_you::CARD_PREFIX);
        }
        if self.local.is_ready() {
            self.mixes.clear();
            self.mix_sources.clear();
            self.mix_loading.clear();
        }
    }
}
