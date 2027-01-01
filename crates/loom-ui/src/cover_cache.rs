mod check;
mod colors;
mod encoded;
pub(crate) mod format;
pub(crate) mod on_screen;
mod pixels;
mod size;
mod source;

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use loom_cache::Freshness;
use loom_domain::CoverArtId;
use rune::{Image, ImageCache};

use crate::{Background, Change, MusicLibrary, Task};

use check::Checks;
use colors::dominant_colors;
pub use colors::{CoverColors, CoverTint, MOST_COLORS};
pub(crate) use colors::{CoverTones, extract_colors};
pub(crate) use pixels::CoverPixels;
use size::{BySize, CoverSize, SizedCover};
use source::{CoverServer, CoverSource, Loaded};

use crate::kept_covers::KeptCovers;

const COVER_RETRY_DELAY: Duration = Duration::from_secs(30);
const DECODED_BUDGET: usize = 48 * 1024 * 1024;
const MAX_DOWNLOADS: usize = 8;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_mins(1);
const FETCH_TASK: &str = "fetch cover";
const TIMEOUT_TASK: &str = "expire cover download";
const RETRY_TASK: &str = "expire cover retry delay";
pub(crate) const COLORS_TASK: &str = "extract cover colors";

enum Cover {
    Loading { stage: Stage, used: u64 },
    Ready(ReadyCover),
    Unavailable(Retry),
}

enum Stage {
    Waiting,
    Decoding { _task: Task },
    Downloading { _task: Task, _timeout: Option<Task> },
}

struct ReadyCover {
    image: Image,
    used: u64,
    extracting: Option<Task>,
    kept: Kept,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kept {
    Checked,
    Due,
    NotAnswered,
}

impl From<Freshness> for Kept {
    fn from(freshness: Freshness) -> Self {
        match freshness {
            Freshness::Checked => Self::Checked,
            Freshness::Due => Self::Due,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    Here,
    Server,
}

enum Retry {
    Scheduled { _task: Task },
    OnRequest(Instant),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CoverArea {
    name: &'static str,
    owner: u64,
}

impl CoverArea {
    #[must_use]
    pub const fn new(name: &'static str) -> Self {
        Self { name, owner: 0 }
    }

    #[must_use]
    pub const fn owned(name: &'static str, owner: u64) -> Self {
        Self { name, owner }
    }
}

impl From<&'static str> for CoverArea {
    fn from(name: &'static str) -> Self {
        Self::new(name)
    }
}

pub struct CoverCache<S: 'static> {
    source: CoverSource,
    pub(crate) images: Arc<ImageCache>,
    background: Background<S>,
    select: fn(&mut S) -> Option<&mut Self>,
    covers: BySize<Cover>,
    shown: HashMap<CoverArea, HashSet<SizedCover>>,
    waiting: VecDeque<SizedCover>,
    downloads: usize,
    checks: Checks,
    colors: HashMap<CoverArtId, Option<CoverColors>>,
    color_requests: HashSet<CoverArtId>,
    decoded_budget: usize,
    access: u64,
}

impl<S: 'static> CoverCache<S> {
    #[must_use]
    pub fn new(
        library: Arc<dyn MusicLibrary>,
        kept: Option<KeptCovers>,
        images: Arc<ImageCache>,
        background: Background<S>,
        select: fn(&mut S) -> Option<&mut Self>,
    ) -> Self {
        Self::with_source(
            Arc::new(move |id, size| library.cover_art(id, size)),
            kept,
            images,
            background,
            select,
        )
    }

    fn with_source(
        server: Arc<CoverServer>,
        kept: Option<KeptCovers>,
        images: Arc<ImageCache>,
        background: Background<S>,
        select: fn(&mut S) -> Option<&mut Self>,
    ) -> Self {
        Self {
            source: CoverSource::new(server, kept, Arc::clone(&images)),
            images,
            background,
            select,
            covers: BySize::new(),
            shown: HashMap::new(),
            waiting: VecDeque::new(),
            downloads: 0,
            checks: Checks::default(),
            colors: HashMap::new(),
            color_requests: HashSet::new(),
            decoded_budget: DECODED_BUDGET,
            access: 0,
        }
    }

    #[must_use]
    pub fn image(&self, id: &CoverArtId) -> Option<&Image> {
        self.image_of(id, CoverSize::Standard)
    }

    #[must_use]
    pub fn sharpest(&self, id: &CoverArtId) -> Option<&Image> {
        self.image_of(id, CoverSize::Large)
            .or_else(|| self.image(id))
    }

    pub(crate) fn sharpest_pixels(&self, id: &CoverArtId) -> Option<CoverPixels> {
        [CoverSize::Large, CoverSize::Standard]
            .into_iter()
            .find_map(|size| Some(self.pixels_of(id, size, self.image_of(id, size)?.clone())))
    }

    fn pixels_of(&self, id: &CoverArtId, size: CoverSize, image: Image) -> CoverPixels {
        let cover = SizedCover {
            id: id.clone(),
            size,
        };
        CoverPixels::new(self.source.clone(), cover, image)
    }

    fn image_of(&self, id: &CoverArtId, size: CoverSize) -> Option<&Image> {
        match self.covers.of(size).get(id) {
            Some(Cover::Ready(cover)) => Some(&cover.image),
            _ => None,
        }
    }

    pub fn cover(&mut self, id: &CoverArtId) -> Option<Image> {
        self.request(id, CoverSize::Standard)
    }

    fn request(&mut self, id: &CoverArtId, size: CoverSize) -> Option<Image> {
        self.access += 1;
        match self.covers.of_mut(size).get_mut(id) {
            Some(Cover::Ready(cover)) => {
                cover.used = self.access;
                return Some(cover.image.clone());
            }
            Some(Cover::Loading { used, .. }) => {
                *used = self.access;
                return None;
            }
            Some(Cover::Unavailable(Retry::OnRequest(deadline))) if *deadline <= Instant::now() => {
            }
            Some(_) => return None,
            None => {}
        }

        let cover = SizedCover {
            id: id.clone(),
            size,
        };
        self.covers.insert(
            cover.clone(),
            Cover::Loading {
                stage: Stage::Waiting,
                used: self.access,
            },
        );
        if self.source.is_here(&cover) {
            self.start(&cover, Origin::Here, |task| Stage::Decoding { _task: task });
        } else {
            self.waiting.push_back(cover);
            self.start_waiting();
        }
        None
    }

    fn has_room(&self) -> bool {
        self.downloads + self.checks.running() < MAX_DOWNLOADS
    }

    fn is_shown(&self, cover: &SizedCover) -> bool {
        self.shown.values().any(|covers| covers.contains(cover))
    }

    fn start_waiting(&mut self) {
        while self.has_room() {
            let Some(cover) = self.waiting.pop_front() else {
                self.start_checks();
                return;
            };
            if !matches!(
                self.covers.get(&cover),
                Some(Cover::Loading {
                    stage: Stage::Waiting,
                    ..
                })
            ) {
                continue;
            }
            let timeout = self.download_timeout(&cover);
            if self.start(&cover, Origin::Server, |task| Stage::Downloading {
                _task: task,
                _timeout: timeout,
            }) {
                self.downloads += 1;
            }
        }
    }

    fn download_timeout(&self, cover: &SizedCover) -> Option<Task> {
        let cover = cover.clone();
        let select = self.select;
        self.background
            .after(TIMEOUT_TASK, DOWNLOAD_TIMEOUT, move |state, _| {
                let Some(cache) = select(state) else {
                    return Change::Silent;
                };
                tracing::warn!(cover_art_id = %cover.id, "a cover download took too long");
                cache.finish(&cover, Loaded::Failed);
                cache.start_waiting();
                Change::Visible
            })
            .inspect_err(|error| tracing::warn!(%error, "could not limit a cover download"))
            .ok()
    }

    fn start(
        &mut self,
        cover: &SizedCover,
        origin: Origin,
        stage: impl FnOnce(Task) -> Stage,
    ) -> bool {
        match self.load(cover, origin) {
            Ok(task) => {
                if let Some(Cover::Loading { stage: current, .. }) = self.covers.get_mut(cover) {
                    *current = stage(task);
                }
                true
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule cover loading");
                self.mark_unavailable(cover);
                false
            }
        }
    }

    fn load(&self, cover: &SizedCover, origin: Origin) -> io::Result<Task> {
        let source = self.source.clone();
        let fetched = cover.clone();
        let finished = cover.clone();
        let select = self.select;
        self.background.run(
            FETCH_TASK,
            move || match origin {
                Origin::Here => source.load_from_here(&fetched),
                Origin::Server => source.download(&fetched),
            },
            move |state, loaded, _| {
                let Some(cache) = select(state) else {
                    return Change::Silent;
                };
                cache.finish(&finished, loaded);
                cache.start_waiting();
                Change::Visible
            },
        )
    }

    fn finish(&mut self, cover: &SizedCover, loaded: Loaded) {
        let Some(Cover::Loading { stage, used }) = self.covers.get_mut(cover) else {
            return;
        };
        if matches!(stage, Stage::Downloading { .. }) {
            self.downloads = self.downloads.saturating_sub(1);
        }
        let used = *used;
        let (image, freshness) = match loaded {
            Loaded::Ready { image, freshness } => (image, freshness),
            Loaded::NotKept => {
                *stage = Stage::Waiting;
                self.waiting.push_back(cover.clone());
                return;
            }
            Loaded::Failed => {
                self.mark_unavailable(cover);
                return;
            }
        };
        self.covers.insert(
            cover.clone(),
            Cover::Ready(ReadyCover {
                image,
                used,
                extracting: None,
                kept: Kept::from(freshness),
            }),
        );
        self.ask_for_check(cover);
        if cover.size == CoverSize::Standard && self.color_requests.remove(&cover.id) {
            let _ = self.colors(&cover.id);
        }
    }

    pub fn show(&mut self, area: impl Into<CoverArea>, ids: HashSet<CoverArtId>) {
        self.show_with_large(area, ids, None);
    }

    pub fn show_with_large(
        &mut self,
        area: impl Into<CoverArea>,
        ids: HashSet<CoverArtId>,
        large: Option<&CoverArtId>,
    ) {
        let requested: Vec<_> = ids
            .into_iter()
            .map(SizedCover::standard)
            .chain(large.cloned().map(SizedCover::large))
            .collect();
        self.shown
            .insert(area.into(), requested.iter().cloned().collect());
        let visible = self.shown.values().flatten().cloned().collect();
        self.retain_visible(&visible);
        for cover in &requested {
            self.request(&cover.id, cover.size);
            self.ask_for_check(cover);
        }
        self.start_waiting();
        if let Some(large) = large {
            self.request_colors(large);
        }
    }

    pub fn hide(&mut self, area: impl Into<CoverArea>) {
        if self.shown.remove(&area.into()).is_none() {
            return;
        }
        let visible = self.shown.values().flatten().cloned().collect();
        self.retain_visible(&visible);
    }

    pub(crate) fn retry_failed(&mut self) {
        for size in [CoverSize::Standard, CoverSize::Large] {
            self.covers
                .of_mut(size)
                .retain(|_, cover| !matches!(cover, Cover::Unavailable(_)));
            for cover in self.covers.of_mut(size).values_mut() {
                if let Cover::Ready(ready) = cover
                    && ready.kept == Kept::NotAnswered
                {
                    ready.kept = Kept::Due;
                }
            }
        }
        let shown: HashSet<SizedCover> = self.shown.values().flatten().cloned().collect();
        for cover in shown {
            self.request(&cover.id, cover.size);
            self.ask_for_check(&cover);
        }
        self.start_waiting();
    }

    #[cfg(test)]
    pub(crate) fn ready(&self) -> impl Iterator<Item = Image> {
        [CoverSize::Standard, CoverSize::Large]
            .into_iter()
            .flat_map(|size| self.covers.of(size).values())
            .filter_map(|cover| match cover {
                Cover::Ready(cover) => Some(cover.image.clone()),
                _ => None,
            })
    }

    #[cfg(test)]
    pub(crate) fn has_every_shown_cover(&self) -> bool {
        let mut shown = self.shown.values().flatten().peekable();
        shown.peek().is_some()
            && shown.all(|cover| matches!(self.covers.get(cover), Some(Cover::Ready(_))))
    }

    #[cfg(test)]
    pub(crate) fn shows(&self, area: impl Into<CoverArea>) -> bool {
        self.shown.contains_key(&area.into())
    }

    #[cfg(test)]
    pub(crate) fn shows_cover(&self, area: impl Into<CoverArea>, id: &CoverArtId) -> bool {
        self.shown
            .get(&area.into())
            .is_some_and(|covers| covers.contains(&SizedCover::standard(id.clone())))
    }

    fn retain_visible(&mut self, visible: &HashSet<SizedCover>) {
        self.access += 1;
        let mut held = HashSet::new();
        let mut off_screen = Vec::new();
        for size in [CoverSize::Standard, CoverSize::Large] {
            self.covers.of_mut(size).retain(|id, cover| {
                let sized = SizedCover {
                    id: id.clone(),
                    size,
                };
                let shown = visible.contains(&sized);
                match cover {
                    Cover::Loading {
                        stage: Stage::Waiting,
                        ..
                    } => return shown,
                    Cover::Ready(cover) if shown => {
                        cover.used = self.access;
                        held.insert(cover.image.id());
                    }
                    Cover::Ready(cover) => off_screen.push((
                        sized,
                        cover.used,
                        cover.image.id(),
                        on_screen::weight(&cover.image),
                    )),
                    Cover::Loading { .. } | Cover::Unavailable(_) => {}
                }
                true
            });
        }

        off_screen.sort_unstable_by_key(|(_, used, ..)| Reverse(*used));
        let mut kept = 0;
        for (cover, _, image, bytes) in off_screen {
            if held.contains(&image) {
                continue;
            }
            if kept + bytes > self.decoded_budget {
                self.covers.remove(&cover);
            } else {
                kept += bytes;
                held.insert(image);
            }
        }
    }

    #[must_use]
    pub(crate) fn is_unavailable(&self, id: &CoverArtId) -> bool {
        matches!(
            self.covers.of(CoverSize::Standard).get(id),
            Some(Cover::Unavailable(_))
        )
    }

    #[must_use]
    pub fn tint(&self, id: &CoverArtId) -> CoverTint {
        match self.colors.get(id) {
            Some(Some(colors)) => CoverTint::Ready(colors.clone()),
            Some(None) => CoverTint::Missing,
            None if self.is_unavailable(id) => CoverTint::Missing,
            None => CoverTint::Pending,
        }
    }

    pub fn request_colors(&mut self, id: &CoverArtId) -> CoverTint {
        let tint = self.colors(id);
        if matches!(tint, CoverTint::Pending)
            && !self.colors.contains_key(id)
            && self.image(id).is_none()
        {
            self.color_requests.insert(id.clone());
        }
        tint
    }

    pub fn colors(&mut self, id: &CoverArtId) -> CoverTint {
        let tint = self.tint(id);
        if self.colors.contains_key(id) {
            return tint;
        }
        let Some(image) = self.cover(id) else {
            return self.tint(id);
        };
        let pixels = self.pixels_of(id, CoverSize::Standard, image);
        let Some(Cover::Ready(cover)) = self.covers.of_mut(CoverSize::Standard).get_mut(id) else {
            return tint;
        };
        if cover.extracting.is_some() {
            return tint;
        }
        let extracted = id.clone();
        let select = self.select;
        match self.background.run(
            COLORS_TASK,
            move || dominant_colors(&pixels.read()?.rgba),
            move |state, colors, _| {
                let Some(cache) = select(state) else {
                    return Change::Silent;
                };
                if let Some(Cover::Ready(cover)) =
                    cache.covers.of_mut(CoverSize::Standard).get_mut(&extracted)
                {
                    cover.extracting = None;
                }
                cache.colors.insert(extracted, colors);
                Change::Visible
            },
        ) {
            Ok(task) => cover.extracting = Some(task),
            Err(error) => {
                tracing::warn!(%error, "could not schedule cover color extraction");
                self.colors.insert(id.clone(), None);
                return CoverTint::Missing;
            }
        }
        tint
    }

    fn mark_unavailable(&mut self, cover: &SizedCover) {
        if cover.size == CoverSize::Standard {
            self.color_requests.remove(&cover.id);
        }
        let select = self.select;
        let retried = cover.clone();
        let retry = match self
            .background
            .after(RETRY_TASK, COVER_RETRY_DELAY, move |state, _| {
                let Some(cache) = select(state) else {
                    return Change::Silent;
                };
                let visible = cache.shown.values().any(|covers| covers.contains(&retried));
                cache.covers.remove(&retried);
                if visible {
                    cache.request(&retried.id, retried.size);
                }
                Change::Visible
            }) {
            Ok(task) => Retry::Scheduled { _task: task },
            Err(error) => {
                tracing::warn!(%error, "could not schedule cover retry");
                Retry::OnRequest(Instant::now() + COVER_RETRY_DELAY)
            }
        };
        self.covers.insert(cover.clone(), Cover::Unavailable(retry));
    }
}

#[cfg(test)]
mod tests;
