use std::sync::Arc;
use std::time::{Duration, SystemTime};

use jiff::civil::Date;
use loom_cache::CacheError;
use loom_domain::{DailyMix, DailySeed, LISTEN_RETENTION, Listen, MusicFolderId, Taste, Track};
use loom_subsonic::SubsonicError;
use thiserror::Error;

use super::catalog::{Scope, catalog};
use super::made_for_you::{Card, daily_card, on_repeat_card};
use crate::background::{Change, Task};
use crate::kept_library::from_one_folder;
use crate::shell::Shell;
use crate::shell::known_pages::Catalog;
use crate::shell::library::{Browser, PageId};
use crate::{ListeningHistory, MusicLibrary};

const LOCAL_MIXES_TASK: &str = "loom-home-local-mixes";
const KNOWN_MIXES_TASK: &str = "loom-home-known-mixes";
const LOCAL_MIXES_GRACE_TASK: &str = "loom-home-local-mixes-grace";
const LOCAL_MIXES_GRACE: Duration = Duration::from_secs(3);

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
    Overdue,
    Ready,
    Unavailable,
}

#[derive(Default)]
pub(super) struct LocalMixes {
    edition: Option<Edition>,
    outcome: Outcome,
    songs: Option<Arc<Catalog>>,
    pub(super) mixes: Vec<Card>,
    pub(super) on_repeat: Option<Card>,
    loading: Option<Task>,
    remembering: Option<Task>,
    grace: Option<Task>,
}

#[derive(Debug, Clone, Copy)]
struct Moment {
    day_start: SystemTime,
    now: SystemTime,
    seed: DailySeed,
}

struct FolderCatalog {
    folder: Option<MusicFolderId>,
    catalog: Arc<Catalog>,
}

type Listed = (Arc<Catalog>, Option<FolderCatalog>);

struct Built {
    listed: Option<FolderCatalog>,
    songs: Option<Arc<Catalog>>,
    mixes: Vec<DailyMix>,
    on_repeat: Vec<Track>,
}

impl LocalMixes {
    pub(super) fn needs_fallback(&self) -> bool {
        matches!(self.outcome, Outcome::Overdue | Outcome::Unavailable)
    }

    pub(super) fn is_loading(&self) -> bool {
        self.outcome == Outcome::Pending || self.loading.is_some()
    }

    pub(super) fn is_ready(&self) -> bool {
        self.outcome == Outcome::Ready
    }

    fn open(&mut self, edition: Edition) {
        match &self.edition {
            Some(current) if *current == edition => return,
            Some(current) if current.folder == edition.folder => {
                self.songs = None;
                self.loading = None;
                self.remembering = None;
                self.grace = None;
            }
            _ => *self = Self::default(),
        }
        self.edition = Some(edition);
    }

    fn show(&mut self, built: Built) -> bool {
        self.remembering = None;
        self.grace = None;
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

fn listed(
    library: &dyn MusicLibrary,
    listens: &[Listen],
    scope: Scope,
) -> Result<Listed, SubsonicError> {
    let mut listed_in = None;
    let songs = from_one_folder(
        library,
        || {
            let songs = catalog(library, listens, scope)?;
            Ok(songs.into_iter().map(Arc::new).collect::<Vec<_>>())
        },
        |folder, _| listed_in = Some(folder),
    )?;
    let catalog = Arc::new(Catalog::new(songs));
    let listed = listed_in.map(|folder| FolderCatalog {
        folder,
        catalog: Arc::clone(&catalog),
    });
    Ok((catalog, listed))
}

fn build(
    history: &dyn ListeningHistory,
    moment: Moment,
    songs: impl FnOnce(&[Listen]) -> Result<Listed, SubsonicError>,
) -> Result<Built, Unbuilt> {
    let earliest = moment
        .day_start
        .checked_sub(LISTEN_RETENTION)
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let listens = history.since(earliest)?;
    let (songs, listed) = songs(&listens)?;
    if songs.is_empty() {
        return Ok(Built {
            listed,
            songs: Some(songs),
            mixes: Vec::new(),
            on_repeat: Vec::new(),
        });
    }
    let before_today: Vec<Listen> = listens
        .iter()
        .filter(|listen| listen.started_at < moment.day_start)
        .cloned()
        .collect();
    let mixes = Taste::new(songs.tracks(), &before_today, moment.day_start).mixes(moment.seed);
    let on_repeat = Taste::new(songs.tracks(), &listens, moment.now).on_repeat();
    Ok(Built {
        listed,
        songs: Some(songs),
        mixes,
        on_repeat,
    })
}

impl Browser {
    fn open_local_mixes(&mut self) -> Moment {
        let today = &self.home.today.now;
        let day = today.date();
        let now = SystemTime::try_from(today.timestamp()).unwrap_or_else(|_| SystemTime::now());
        let day_start = today
            .start_of_day()
            .ok()
            .and_then(|start| SystemTime::try_from(start.timestamp()).ok())
            .unwrap_or(now);
        let folder = self.folders.chosen.clone();
        self.home.local.open(Edition { day, folder });
        Moment {
            day_start,
            now,
            seed: DailySeed::from(day),
        }
    }
}

impl Shell {
    pub(in crate::shell) fn start_known_mixes(&mut self, owner: PageId) {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return;
        };
        let Some(catalog) = browser.known.catalog().map(Arc::clone) else {
            return;
        };
        let moment = browser.open_local_mixes();
        if browser.home.local.is_ready() {
            return;
        }
        let history = Arc::clone(&browser.history);
        let task = self.background.run(
            KNOWN_MIXES_TASK,
            move || build(history.as_ref(), moment, |_| Ok((catalog, None))),
            move |shell: &mut Shell, result, _tx| shell.finish_known_mixes(owner, result),
        );
        match task {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.home.local.remembering = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not schedule the mixes of the last time"),
        }
    }

    fn finish_known_mixes(&mut self, owner: PageId, result: Result<Built, Unbuilt>) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        browser.home.local.remembering = None;
        match result {
            Ok(built) if !built.mixes.is_empty() && !browser.home.local.is_ready() => {
                browser.home.show_local_mixes(built);
                Change::Visible
            }
            Ok(_) => Change::Silent,
            Err(error) => {
                tracing::warn!(%error, "could not build the mixes of the last time");
                Change::Silent
            }
        }
    }

    pub(super) fn start_local_mixes(&mut self, owner: PageId) {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return;
        };
        let moment = browser.open_local_mixes();
        if browser.home.local.loading.is_some() {
            return;
        }
        let scope = if browser.folders.chosen.is_none() {
            Scope::WholeLibrary
        } else {
            Scope::MusicFolder
        };
        let cached = browser.home.local.songs.clone();
        let library = Arc::clone(&browser.library);
        let history = Arc::clone(&browser.history);
        let task = self.background.run(
            LOCAL_MIXES_TASK,
            move || {
                build(history.as_ref(), moment, |listens| match cached {
                    Some(songs) => Ok((songs, None)),
                    None => listed(library.as_ref(), listens, scope),
                })
            },
            move |shell: &mut Shell, result, _tx| shell.finish_local_mixes(owner, result),
        );
        match task {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.home.local.loading = Some(task);
                }
                self.start_local_mixes_grace(owner);
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule the daily mixes");
                self.finish_local_mixes(owner, Ok(Built::nothing()));
            }
        }
    }

    fn start_local_mixes_grace(&mut self, owner: PageId) {
        let waiting = self
            .browser_owned(owner)
            .is_some_and(|browser| browser.home.local.outcome == Outcome::Pending);
        if !waiting {
            return;
        }
        let task = self.background.after(
            LOCAL_MIXES_GRACE_TASK,
            LOCAL_MIXES_GRACE,
            move |shell: &mut Shell, _tx| {
                if let Some(browser) = shell.browser_owned_mut(owner) {
                    browser.home.local.outcome = Outcome::Overdue;
                    shell.start_fallback_mixes(owner);
                }
                Change::Silent
            },
        );
        match task {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.home.local.grace = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not schedule the wait for the daily mixes"),
        }
    }

    fn finish_local_mixes(&mut self, owner: PageId, result: Result<Built, Unbuilt>) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        browser.home.local.loading = None;
        let mut built = match result {
            Ok(built) => built,
            Err(error) => {
                tracing::warn!(%error, "could not build the daily mixes");
                if browser.home.local.is_ready() {
                    return Change::Silent;
                }
                Built::nothing()
            }
        };
        let listed = built.listed.take();
        if let Some(songs) = &built.songs {
            browser.known.keep_catalog(Arc::clone(songs));
        }
        browser.home.local.songs = built.songs.take();
        browser.home.show_local_mixes(built);
        if let Some(FolderCatalog { folder, catalog }) = listed {
            self.keep(owner, move |kept| {
                kept.keep_songs(folder, catalog.songs());
            });
        }
        self.show_known_album(owner);
        self.start_fallback_mixes(owner);
        Change::Visible
    }
}

impl Built {
    fn nothing() -> Self {
        Self {
            listed: None,
            songs: None,
            mixes: Vec::new(),
            on_repeat: Vec::new(),
        }
    }
}

impl super::Home {
    fn show_local_mixes(&mut self, built: Built) {
        if self.local.show(built) {
            self.bump_cover(super::made_for_you::CARD_PREFIX);
        }
        if self.local.is_ready() {
            self.mixes.clear();
            self.mix_sources.clear();
            self.mix_loading.clear();
            self.mixes_left = 0;
        }
    }
}
