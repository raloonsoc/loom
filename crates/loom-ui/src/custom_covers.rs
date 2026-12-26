mod edit;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

use loom_domain::PlaylistId;
use rune::{Image, ImageCache};

use crate::cover_cache::format::{decode, supported};
use crate::{Background, Change, PlaylistCovers, Task};

use edit::{Edit, Input, PendingEdit, PreparedCover, Saved};

const MAX_COVER_BYTES: usize = 10 * 1024 * 1024;
const LOAD_TASK: &str = "load playlist cover";
const PREPARE_TASK: &str = "prepare playlist cover";
const WRITE_TASK: &str = "write playlist cover";

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CoverRejected {
    #[error("That file isn't a JPEG, PNG, GIF or WebP image.")]
    NotAnImage,
    #[error("That image is larger than 10 MB.")]
    TooLarge,
    #[error("Couldn't read that file.")]
    Unreadable,
    #[error("Couldn't save the playlist cover on this device.")]
    NotSaved,
}

#[derive(Default)]
struct PlaylistCover {
    saved: Saved,
    loading: Option<Task>,
    edits: VecDeque<PendingEdit>,
    writing: Option<Task>,
}

impl PlaylistCover {
    fn image(&self, store: &Arc<dyn PlaylistCovers>) -> Option<&Image> {
        for pending in self
            .edits
            .iter()
            .rev()
            .filter(|pending| Arc::ptr_eq(&pending.store, store))
        {
            match &pending.edit {
                Edit::Save(cover) => return Some(&cover.image),
                Edit::Reset => return None,
                Edit::Preparing { .. } => {}
            }
        }
        match &self.saved {
            Saved::Loaded(image) => image.as_ref(),
            Saved::Unloaded => None,
        }
    }
}

pub struct CustomCovers<S: 'static> {
    store: Arc<dyn PlaylistCovers>,
    images: Arc<ImageCache>,
    background: Background<S>,
    select: fn(&mut S) -> Option<&mut Self>,
    rejection_handler: Option<fn(&mut S, CoverRejected)>,
    covers: HashMap<PlaylistId, PlaylistCover>,
    rejections: Vec<CoverRejected>,
    sequence: u64,
}

impl<S: 'static> CustomCovers<S> {
    #[must_use]
    pub fn new(
        store: Arc<dyn PlaylistCovers>,
        images: Arc<ImageCache>,
        background: Background<S>,
        select: fn(&mut S) -> Option<&mut Self>,
    ) -> Self {
        Self {
            store,
            images,
            background,
            select,
            rejection_handler: None,
            covers: HashMap::new(),
            rejections: Vec::new(),
            sequence: 0,
        }
    }

    #[must_use]
    pub fn with_rejection_handler(mut self, handler: fn(&mut S, CoverRejected)) -> Self {
        self.rejection_handler = Some(handler);
        self
    }

    pub fn switch_store(&mut self, store: Arc<dyn PlaylistCovers>) {
        self.store = store;
        for cover in self.covers.values_mut() {
            cover.loading = None;
            cover.saved = Saved::Unloaded;
        }
        let playlists: Vec<PlaylistId> = self.covers.keys().cloned().collect();
        for playlist in playlists {
            self.write_next(&playlist);
        }
    }

    #[must_use]
    pub fn image(&self, playlist: &PlaylistId) -> Option<&Image> {
        self.covers
            .get(playlist)
            .and_then(|cover| cover.image(&self.store))
    }

    pub fn cover(&mut self, playlist: &PlaylistId) -> Option<Image> {
        self.load_saved(playlist);
        self.image(playlist).cloned()
    }

    #[must_use]
    pub fn has_custom(&self, playlist: &PlaylistId) -> bool {
        self.image(playlist).is_some()
    }

    pub fn take_rejections(&mut self) -> impl Iterator<Item = CoverRejected> + '_ {
        self.rejections.drain(..)
    }

    pub fn choose_file(&mut self, playlist: PlaylistId, path: PathBuf) {
        self.prepare(playlist, Input::File(path));
    }

    pub fn apply(&mut self, playlist: PlaylistId, bytes: Vec<u8>) {
        if bytes.len() > MAX_COVER_BYTES {
            self.rejections.push(CoverRejected::TooLarge);
        } else if !supported(&bytes) {
            self.rejections.push(CoverRejected::NotAnImage);
        } else {
            self.prepare(playlist, Input::Bytes(bytes));
        }
    }

    pub fn reset(&mut self, playlist: &PlaylistId) {
        self.sequence += 1;
        let store = Arc::clone(&self.store);
        self.covers
            .entry(playlist.clone())
            .or_default()
            .edits
            .push_back(PendingEdit {
                sequence: self.sequence,
                store,
                edit: Edit::Reset,
            });
        self.write_next(playlist);
    }

    fn prepare(&mut self, playlist: PlaylistId, input: Input) {
        let images = Arc::clone(&self.images);
        let select = self.select;
        let result_id = playlist.clone();
        let launch_rejection = input.launch_rejection();
        self.sequence += 1;
        let sequence = self.sequence;
        let store = Arc::clone(&self.store);
        match self.background.run(
            PREPARE_TASK,
            move || input.prepare(&images),
            move |state, result, _| {
                if with_covers(state, select, |covers| {
                    covers.prepared(&result_id, sequence, result);
                }) {
                    Change::Visible
                } else {
                    Change::Silent
                }
            },
        ) {
            Ok(task) => self
                .covers
                .entry(playlist)
                .or_default()
                .edits
                .push_back(PendingEdit {
                    sequence,
                    store,
                    edit: Edit::Preparing { _task: task },
                }),
            Err(error) => {
                tracing::warn!(%error, "could not schedule playlist cover preparation");
                self.rejections.push(launch_rejection);
            }
        }
    }

    fn prepared(
        &mut self,
        playlist: &PlaylistId,
        sequence: u64,
        result: Result<PreparedCover, CoverRejected>,
    ) {
        let Some(cover) = self.covers.get_mut(playlist) else {
            return;
        };
        match result {
            Ok(edit) => {
                if let Some(pending) = cover
                    .edits
                    .iter_mut()
                    .find(|pending| pending.sequence == sequence)
                {
                    pending.edit = Edit::Save(edit);
                }
            }
            Err(rejection) => {
                let current = cover
                    .edits
                    .iter()
                    .find(|pending| pending.sequence == sequence)
                    .is_some_and(|pending| Arc::ptr_eq(&pending.store, &self.store));
                cover.edits.retain(|pending| pending.sequence != sequence);
                if current {
                    self.rejections.push(rejection);
                }
            }
        }
        self.write_next(playlist);
    }

    fn load_saved(&mut self, playlist: &PlaylistId) {
        let cover = self.covers.entry(playlist.clone()).or_default();
        if cover.loading.is_some() || matches!(cover.saved, Saved::Loaded(_)) {
            return;
        }
        let store = Arc::clone(&self.store);
        let images = Arc::clone(&self.images);
        let id = playlist.clone();
        let result_id = playlist.clone();
        let select = self.select;
        match self.background.run(
            LOAD_TASK,
            move || read_saved(store.as_ref(), &images, &id),
            move |state, image, _| {
                if with_covers(state, select, |covers| {
                    if let Some(cover) = covers.covers.get_mut(&result_id) {
                        cover.saved = Saved::Loaded(image);
                        cover.loading = None;
                        covers.write_next(&result_id);
                    }
                }) {
                    Change::Visible
                } else {
                    Change::Silent
                }
            },
        ) {
            Ok(task) => cover.loading = Some(task),
            Err(error) => {
                tracing::warn!(%error, "could not schedule loading the saved playlist cover");
                cover.saved = Saved::Loaded(None);
            }
        }
    }

    fn write_next(&mut self, playlist: &PlaylistId) {
        self.load_saved(playlist);
        let Some(cover) = self.covers.get_mut(playlist) else {
            return;
        };
        if cover.loading.is_some() || cover.writing.is_some() {
            return;
        }
        while let Some((store, write)) = cover.edits.front().and_then(|pending| {
            pending
                .edit
                .write()
                .map(|write| (Arc::clone(&pending.store), write))
        }) {
            let id = playlist.clone();
            let result_id = playlist.clone();
            let select = self.select;
            match self.background.run(
                WRITE_TASK,
                move || write.persist(store.as_ref(), &id),
                move |state, saved, _| {
                    if with_covers(state, select, |covers| {
                        if let Some(cover) = covers.covers.get_mut(&result_id) {
                            cover.writing = None;
                            finish_write(cover, &covers.store, saved, &mut covers.rejections);
                            covers.write_next(&result_id);
                        }
                    }) {
                        Change::Visible
                    } else {
                        Change::Silent
                    }
                },
            ) {
                Ok(task) => {
                    cover.writing = Some(task);
                    return;
                }
                Err(error) => {
                    tracing::warn!(%error, "could not schedule the playlist cover write");
                    finish_write(cover, &self.store, false, &mut self.rejections);
                }
            }
        }
    }
}

fn with_covers<S: 'static>(
    state: &mut S,
    select: fn(&mut S) -> Option<&mut CustomCovers<S>>,
    update: impl FnOnce(&mut CustomCovers<S>),
) -> bool {
    let (handler, rejected) = {
        let Some(covers) = select(state) else {
            return false;
        };
        let before = covers.rejections.len();
        update(covers);
        (
            covers.rejection_handler,
            covers.rejections[before..].to_vec(),
        )
    };
    if let Some(handler) = handler {
        for rejection in rejected {
            handler(state, rejection);
        }
    }
    true
}

fn finish_write(
    cover: &mut PlaylistCover,
    current_store: &Arc<dyn PlaylistCovers>,
    saved: bool,
    rejections: &mut Vec<CoverRejected>,
) {
    let Some(pending) = cover.edits.pop_front() else {
        return;
    };
    if !Arc::ptr_eq(&pending.store, current_store) {
        return;
    }
    match pending.edit {
        Edit::Save(prepared) if saved => cover.saved = Saved::Loaded(Some(prepared.image)),
        Edit::Save(_) => rejections.push(CoverRejected::NotSaved),
        Edit::Reset => cover.saved = Saved::Loaded(None),
        Edit::Preparing { .. } => {}
    }
}

#[tracing::instrument(skip_all, fields(playlist_id = %playlist))]
fn read_saved(
    store: &dyn PlaylistCovers,
    images: &ImageCache,
    playlist: &PlaylistId,
) -> Option<Image> {
    match store.load(playlist) {
        Ok(Some(bytes)) => decode(images, Arc::from(bytes)),
        Ok(None) => None,
        Err(error) => {
            tracing::warn!(%error, "could not read the saved playlist cover");
            None
        }
    }
}

#[cfg(test)]
mod tests;
