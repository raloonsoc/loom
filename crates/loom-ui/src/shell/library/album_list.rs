use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use loom_domain::{Album, AlbumSort};
use loom_subsonic::{AlbumListType, MAX_PAGE_SIZE, Page, SubsonicError};

use super::PageId;
use crate::MusicLibrary;
use crate::background::{Background, Change, Task};
use crate::shell::Shell;
use crate::shell::sidebar::LibraryView;

const FIRST_PAGE_OFFSET: u32 = 0;
const ALBUM_COUNT_SUFFIX: &str = "albums";
pub(crate) const ALBUM_PAGE_TASK: &str = "loom-album-page";
pub(crate) const ALBUM_REFRESH_TASK: &str = "loom-album-refresh";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlbumLoad {
    Loading,
    Complete,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlbumSlot {
    View(LibraryView),
    Filtered,
}

pub struct AlbumList {
    pub list: AlbumListType,
    pub albums: Vec<Album>,
    pub load: AlbumLoad,
    pub revision: u64,
    pub count_label: String,
    pub(crate) visible_albums: Rc<RefCell<Range<usize>>>,
    task: Option<Task>,
}

impl AlbumList {
    pub(crate) fn new(list: AlbumListType) -> Self {
        Self {
            list,
            albums: Vec::new(),
            load: AlbumLoad::Loading,
            revision: 0,
            count_label: String::new(),
            visible_albums: Rc::new(RefCell::new(0..0)),
            task: None,
        }
    }

    pub(crate) fn sort(&mut self, sort: AlbumSort) {
        self.task = None;
        self.list = AlbumListType::from(sort);
        self.albums.clear();
        self.count_label.clear();
        self.load = AlbumLoad::Loading;
        self.revision += 1;
    }

    fn append(&mut self, albums: Vec<Album>) {
        self.albums.extend(albums);
        self.count_label = format!("{} {ALBUM_COUNT_SUFFIX}", self.albums.len());
        self.revision += 1;
    }

    fn replace(&mut self, albums: Vec<Album>) {
        self.albums = albums;
        self.count_label = format!("{} {ALBUM_COUNT_SUFFIX}", self.albums.len());
        self.revision += 1;
        self.load = AlbumLoad::Complete;
    }

    fn finish(&mut self, load: AlbumLoad) {
        self.load = load;
        self.task = None;
    }
}

fn all_albums(
    library: &dyn MusicLibrary,
    list: &AlbumListType,
) -> Result<Vec<Album>, SubsonicError> {
    let mut albums = Vec::new();
    loop {
        let offset = u32::try_from(albums.len()).unwrap_or(u32::MAX);
        let Ok(page) = Page::new(MAX_PAGE_SIZE, offset) else {
            return Ok(albums);
        };
        let received = library.albums(list, page)?;
        let complete = received.len() < usize::from(MAX_PAGE_SIZE);
        albums.extend(received);
        if complete {
            return Ok(albums);
        }
    }
}

impl Shell {
    pub(crate) fn start_album_load(&mut self, owner: PageId, slot: AlbumSlot, page: PageId) {
        let Some(list) = self
            .album_list(owner, slot, page)
            .map(|list| list.list.clone())
        else {
            return;
        };
        let background = self.background.clone();
        self.schedule_album_page(&background, owner, slot, page, list, FIRST_PAGE_OFFSET);
    }

    pub(crate) fn refresh_album_list(&mut self, owner: PageId, slot: AlbumSlot, page: PageId) {
        let Some(list) = self
            .album_list(owner, slot, page)
            .and_then(|list| (list.load != AlbumLoad::Loading).then(|| list.list.clone()))
        else {
            return;
        };
        let Some(library) = self
            .browser_owned(owner)
            .map(|browser| Arc::clone(&browser.library))
        else {
            return;
        };
        let background = self.background.clone();
        let work_list = list.clone();
        let scheduled = background.run(
            ALBUM_REFRESH_TASK,
            move || all_albums(library.as_ref(), &work_list),
            move |shell, result, _| shell.apply_album_refresh(owner, slot, page, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(list) = self.album_list_mut(owner, slot, page) {
                    list.task = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not refresh the albums"),
        }
    }

    fn schedule_album_page(
        &mut self,
        background: &Background<Shell>,
        owner: PageId,
        slot: AlbumSlot,
        page: PageId,
        list: AlbumListType,
        offset: u32,
    ) {
        let Ok(request) = Page::new(MAX_PAGE_SIZE, offset) else {
            return;
        };
        let Some(library) = self
            .browser_owned(owner)
            .map(|browser| Arc::clone(&browser.library))
        else {
            return;
        };
        let work_list = list.clone();
        let scheduled = background.run(
            ALBUM_PAGE_TASK,
            move || library.albums(&work_list, request),
            move |shell, result, _| shell.apply_album_page(owner, slot, page, list, offset, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(list) = self.album_list_mut(owner, slot, page) {
                    list.task = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not load an album page");
                if let Some(list) = self.album_list_mut(owner, slot, page) {
                    list.finish(AlbumLoad::Failed);
                }
            }
        }
    }

    pub(super) fn apply_album_page(
        &mut self,
        owner: PageId,
        slot: AlbumSlot,
        page: PageId,
        list: AlbumListType,
        offset: u32,
        result: Result<Vec<Album>, SubsonicError>,
    ) -> Change {
        let Some(list_state) = self.album_list_mut(owner, slot, page) else {
            return Change::Silent;
        };
        let albums = match result {
            Ok(albums) => albums,
            Err(error) => {
                tracing::warn!(%error, "could not load an album page");
                list_state.finish(AlbumLoad::Failed);
                return Change::Visible;
            }
        };
        let received = albums.len();
        let complete = received < usize::from(MAX_PAGE_SIZE);
        list_state.append(albums);
        if let Some(browser) = self.browser_owned_mut(owner) {
            browser.sync_decades();
        }
        if complete {
            if let Some(list_state) = self.album_list_mut(owner, slot, page) {
                list_state.finish(AlbumLoad::Complete);
            }
            return Change::Visible;
        }
        if let Some(list_state) = self.album_list_mut(owner, slot, page) {
            list_state.task = None;
        }
        let next_offset = offset.saturating_add(u32::try_from(received).unwrap_or(u32::MAX));
        let background = self.background.clone();
        self.schedule_album_page(&background, owner, slot, page, list, next_offset);
        Change::Visible
    }

    pub(super) fn apply_album_refresh(
        &mut self,
        owner: PageId,
        slot: AlbumSlot,
        page: PageId,
        result: Result<Vec<Album>, SubsonicError>,
    ) -> Change {
        let Some(list) = self.album_list_mut(owner, slot, page) else {
            return Change::Silent;
        };
        match result {
            Ok(albums) => {
                list.replace(albums);
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.sync_decades();
                }
                Change::Visible
            }
            Err(error) => {
                tracing::warn!(%error, "could not refresh the albums");
                list.task = None;
                Change::Silent
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::Settings;
    use loom_subsonic::{AlbumListType, MAX_PAGE_SIZE};

    use super::AlbumLoad;
    use crate::fixtures::{ALBUM_GENRES, FakeLibrary};
    use crate::shell::AlbumFilter;
    use crate::shell::test_support::{open_library, pump, settle};

    #[test]
    fn a_genre_filter_loads_every_page_for_thousands_of_albums() {
        let page_size = usize::from(MAX_PAGE_SIZE);
        let folk_albums = page_size * 2 + 7;
        let total = folk_albums * ALBUM_GENRES.len();
        let Some((mut runtime, executor, connector)) =
            open_library(FakeLibrary::with_albums(total), Settings::default())
        else {
            unreachable!("the test setup is available");
        };
        pump(&mut runtime, &executor);
        let before = connector.library.album_requests().len();
        runtime.update(|shell, _| {
            shell.open_album_filter(AlbumFilter::Genre("Folk".into()));
        });
        pump(&mut runtime, &executor);
        settle(&mut runtime);
        let Some(filtered) = runtime
            .state
            .browser()
            .and_then(|browser| browser.filtered.as_ref())
        else {
            unreachable!("the filtered page is present");
        };
        assert_eq!(filtered.albums.load, AlbumLoad::Complete);
        assert_eq!(filtered.albums.albums.len(), folk_albums);
        let genre_requests = connector.library.album_requests()[before..]
            .iter()
            .filter(|list| **list == AlbumListType::ByGenre("Folk".into()))
            .count();
        assert_eq!(genre_requests, 3);
    }
}
