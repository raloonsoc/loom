mod colors;
mod encoded;
pub(crate) mod format;

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use loom_domain::CoverArtId;
use loom_subsonic::SubsonicError;
use rune::{Image, ImageCache};

use crate::{Background, Change, MusicLibrary, Task};

use colors::extract_colors;
pub use colors::{CoverColors, CoverTint, MOST_COLORS};
use encoded::EncodedCovers;
use format::decode;

const COVER_FETCH_SIZE: NonZeroU32 = match NonZeroU32::new(400) {
    Some(size) => size,
    None => NonZeroU32::MIN,
};
const COVER_RETRY_DELAY: Duration = Duration::from_secs(30);
const ENCODED_BUDGET: usize = 64 * 1024 * 1024;
const DECODED_BUDGET: usize = 48 * 1024 * 1024;
const MAX_DOWNLOADS: usize = 8;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_mins(1);
const FETCH_TASK: &str = "fetch cover";
const TIMEOUT_TASK: &str = "expire cover download";
const RETRY_TASK: &str = "expire cover retry delay";
pub(crate) const COLORS_TASK: &str = "extract cover colors";

type CoverSource = dyn Fn(&CoverArtId, NonZeroU32) -> Result<Vec<u8>, SubsonicError> + Send + Sync;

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
    source: Arc<CoverSource>,
    images: Arc<ImageCache>,
    background: Background<S>,
    select: fn(&mut S) -> Option<&mut Self>,
    covers: HashMap<CoverArtId, Cover>,
    shown: HashMap<CoverArea, HashSet<CoverArtId>>,
    waiting: VecDeque<CoverArtId>,
    downloads: usize,
    colors: HashMap<CoverArtId, Option<CoverColors>>,
    color_requests: HashSet<CoverArtId>,
    encoded: Arc<Mutex<EncodedCovers>>,
    decoded_budget: usize,
    access: u64,
}

impl<S: 'static> CoverCache<S> {
    #[must_use]
    pub fn new(
        library: Arc<dyn MusicLibrary>,
        images: Arc<ImageCache>,
        background: Background<S>,
        select: fn(&mut S) -> Option<&mut Self>,
    ) -> Self {
        Self::with_source(
            Arc::new(move |id, size| library.cover_art(id, size)),
            images,
            background,
            select,
        )
    }

    fn with_source(
        source: Arc<CoverSource>,
        images: Arc<ImageCache>,
        background: Background<S>,
        select: fn(&mut S) -> Option<&mut Self>,
    ) -> Self {
        Self {
            source,
            images,
            background,
            select,
            covers: HashMap::new(),
            shown: HashMap::new(),
            waiting: VecDeque::new(),
            downloads: 0,
            colors: HashMap::new(),
            color_requests: HashSet::new(),
            encoded: Arc::new(Mutex::new(EncodedCovers::new(ENCODED_BUDGET))),
            decoded_budget: DECODED_BUDGET,
            access: 0,
        }
    }

    #[must_use]
    pub fn image(&self, id: &CoverArtId) -> Option<&Image> {
        match self.covers.get(id) {
            Some(Cover::Ready(cover)) => Some(&cover.image),
            _ => None,
        }
    }

    pub fn cover(&mut self, id: &CoverArtId) -> Option<Image> {
        self.access += 1;
        match self.covers.get_mut(id) {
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

        self.covers.insert(
            id.clone(),
            Cover::Loading {
                stage: Stage::Waiting,
                used: self.access,
            },
        );
        if self.downloaded(id) {
            self.start(id, |task| Stage::Decoding { _task: task });
        } else {
            self.waiting.push_back(id.clone());
            self.start_waiting();
        }
        None
    }

    fn downloaded(&self, id: &CoverArtId) -> bool {
        self.encoded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(id)
    }

    fn start_waiting(&mut self) {
        while self.downloads < MAX_DOWNLOADS {
            let Some(id) = self.waiting.pop_front() else {
                return;
            };
            if !matches!(
                self.covers.get(&id),
                Some(Cover::Loading {
                    stage: Stage::Waiting,
                    ..
                })
            ) {
                continue;
            }
            let timeout = self.download_timeout(&id);
            if self.start(&id, |task| Stage::Downloading {
                _task: task,
                _timeout: timeout,
            }) {
                self.downloads += 1;
            }
        }
    }

    fn download_timeout(&self, id: &CoverArtId) -> Option<Task> {
        let id = id.clone();
        let select = self.select;
        self.background
            .after(TIMEOUT_TASK, DOWNLOAD_TIMEOUT, move |state, _| {
                let Some(cache) = select(state) else {
                    return Change::Silent;
                };
                tracing::warn!(cover_art_id = %id, "a cover download took too long");
                cache.finish(id, None);
                cache.start_waiting();
                Change::Visible
            })
            .inspect_err(|error| tracing::warn!(%error, "could not limit a cover download"))
            .ok()
    }

    fn start(&mut self, id: &CoverArtId, stage: impl FnOnce(Task) -> Stage) -> bool {
        match self.load(id) {
            Ok(task) => {
                if let Some(Cover::Loading { stage: current, .. }) = self.covers.get_mut(id) {
                    *current = stage(task);
                }
                true
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule cover loading");
                self.mark_unavailable(id);
                false
            }
        }
    }

    fn load(&self, id: &CoverArtId) -> io::Result<Task> {
        let source = Arc::clone(&self.source);
        let images = Arc::clone(&self.images);
        let encoded = Arc::clone(&self.encoded);
        let fetch_id = id.clone();
        let result_id = id.clone();
        let select = self.select;
        self.background.run(
            FETCH_TASK,
            move || load(source.as_ref(), &encoded, &images, &fetch_id),
            move |state, image, _| {
                let Some(cache) = select(state) else {
                    return Change::Silent;
                };
                cache.finish(result_id, image);
                cache.start_waiting();
                Change::Visible
            },
        )
    }

    fn finish(&mut self, id: CoverArtId, image: Option<Image>) {
        let Some(Cover::Loading { stage, used }) = self.covers.get(&id) else {
            return;
        };
        if matches!(stage, Stage::Downloading { .. }) {
            self.downloads = self.downloads.saturating_sub(1);
        }
        let used = *used;
        let Some(image) = image else {
            self.mark_unavailable(&id);
            return;
        };
        let requested = self.color_requests.remove(&id);
        self.covers.insert(
            id.clone(),
            Cover::Ready(ReadyCover {
                image,
                used,
                extracting: None,
            }),
        );
        if requested {
            let _ = self.colors(&id);
        }
    }

    pub fn show(&mut self, area: impl Into<CoverArea>, ids: HashSet<CoverArtId>) {
        let requested: Vec<_> = ids.iter().cloned().collect();
        self.shown.insert(area.into(), ids);
        let visible = self.shown.values().flatten().cloned().collect();
        self.retain_visible(&visible);
        for id in &requested {
            self.cover(id);
        }
    }

    pub fn hide(&mut self, area: impl Into<CoverArea>) {
        if self.shown.remove(&area.into()).is_none() {
            return;
        }
        let visible = self.shown.values().flatten().cloned().collect();
        self.retain_visible(&visible);
    }

    #[cfg(test)]
    pub(crate) fn shows(&self, area: impl Into<CoverArea>) -> bool {
        self.shown.contains_key(&area.into())
    }

    #[cfg(test)]
    pub(crate) fn shows_cover(&self, area: impl Into<CoverArea>, id: &CoverArtId) -> bool {
        self.shown
            .get(&area.into())
            .is_some_and(|ids| ids.contains(id))
    }

    fn retain_visible(&mut self, visible: &HashSet<CoverArtId>) {
        self.covers.retain(|id, cover| {
            visible.contains(id)
                || !matches!(
                    cover,
                    Cover::Loading {
                        stage: Stage::Waiting,
                        ..
                    }
                )
        });

        self.access += 1;
        let mut held = HashSet::new();
        let mut off_screen = Vec::new();
        for (id, cover) in &mut self.covers {
            let Cover::Ready(cover) = cover else {
                continue;
            };
            if visible.contains(id) {
                cover.used = self.access;
                held.insert(cover.image.id());
            } else {
                off_screen.push((
                    id.clone(),
                    cover.used,
                    cover.image.id(),
                    cover.image.decoded_bytes(),
                ));
            }
        }

        off_screen.sort_unstable_by_key(|(_, used, ..)| Reverse(*used));
        let mut kept = 0;
        for (id, _, image, bytes) in off_screen {
            if held.contains(&image) {
                continue;
            }
            if kept + bytes > self.decoded_budget {
                self.covers.remove(&id);
            } else {
                kept += bytes;
                held.insert(image);
            }
        }
    }

    #[must_use]
    pub fn tint(&self, id: &CoverArtId) -> CoverTint {
        match self.colors.get(id) {
            Some(Some(colors)) => CoverTint::Ready(colors.clone()),
            Some(None) => CoverTint::Missing,
            None if matches!(self.covers.get(id), Some(Cover::Unavailable(_))) => {
                CoverTint::Missing
            }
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
        let Some(Cover::Ready(cover)) = self.covers.get_mut(id) else {
            return tint;
        };
        if cover.extracting.is_some() {
            return tint;
        }
        let id = id.clone();
        let select = self.select;
        match self.background.run(
            COLORS_TASK,
            move || extract_colors(&image),
            move |state, colors, _| {
                let Some(cache) = select(state) else {
                    return Change::Silent;
                };
                if let Some(Cover::Ready(cover)) = cache.covers.get_mut(&id) {
                    cover.extracting = None;
                }
                cache.colors.insert(id, colors);
                Change::Visible
            },
        ) {
            Ok(task) => cover.extracting = Some(task),
            Err(error) => {
                tracing::warn!(%error, "could not schedule cover color extraction");
                return CoverTint::Missing;
            }
        }
        tint
    }

    fn mark_unavailable(&mut self, id: &CoverArtId) {
        self.color_requests.remove(id);
        let select = self.select;
        let result_id = id.clone();
        let retry = match self
            .background
            .after(RETRY_TASK, COVER_RETRY_DELAY, move |state, _| {
                let Some(cache) = select(state) else {
                    return Change::Silent;
                };
                let visible = cache.shown.values().any(|ids| ids.contains(&result_id));
                cache.covers.remove(&result_id);
                if visible {
                    cache.cover(&result_id);
                }
                Change::Visible
            }) {
            Ok(task) => Retry::Scheduled { _task: task },
            Err(error) => {
                tracing::warn!(%error, "could not schedule cover retry");
                Retry::OnRequest(Instant::now() + COVER_RETRY_DELAY)
            }
        };
        self.covers.insert(id.clone(), Cover::Unavailable(retry));
    }
}

fn load(
    source: &CoverSource,
    encoded: &Mutex<EncodedCovers>,
    images: &ImageCache,
    id: &CoverArtId,
) -> Option<Image> {
    let downloaded = encoded
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(id);
    if let Some(bytes) = downloaded {
        return decode(images, bytes);
    }
    let bytes = fetch(source, id)?;
    let image = decode(images, Arc::clone(&bytes))?;
    encoded
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(id, bytes);
    Some(image)
}

#[tracing::instrument(skip_all, fields(cover_art_id = %id))]
fn fetch(source: &CoverSource, id: &CoverArtId) -> Option<Arc<[u8]>> {
    match source(id, COVER_FETCH_SIZE) {
        Ok(bytes) => Some(Arc::from(bytes)),
        Err(error) => {
            tracing::debug!(%error, "cover art unavailable");
            None
        }
    }
}

#[cfg(test)]
mod tests;
