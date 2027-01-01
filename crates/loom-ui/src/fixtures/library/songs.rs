use std::sync::PoisonError;

use loom_domain::{Track, TrackId};
use loom_subsonic::{ErrorCode, Page, RequestError, SubsonicError};

use super::FakeLibrary;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SongAnswer {
    #[default]
    Listed,
    Unreachable,
    Rejected,
}

impl FakeLibrary {
    pub fn with_song_catalog(mut self, songs: Vec<Track>) -> Self {
        self.song_catalog = songs;
        self
    }

    pub fn every_song(&self) -> &[Track] {
        &self.song_catalog
    }

    pub fn with_song_page_limit(mut self, limit: usize) -> Self {
        self.song_page_limit = Some(limit);
        self
    }

    pub fn song_requests(&self) -> Vec<Page> {
        self.song_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn answer_songs(&self, answer: SongAnswer) {
        *self
            .song_answer
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = answer;
    }

    pub fn song_lookups(&self) -> Vec<TrackId> {
        self.song_lookups
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn found_song(&self, id: &TrackId) -> Result<Track, SubsonicError> {
        self.song_lookups
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(id.clone());
        self.song_catalog
            .iter()
            .find(|song| song.id == *id)
            .cloned()
            .ok_or(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            })
    }

    pub(super) fn listed_songs(&self, page: Page) -> Result<Vec<Track>, SubsonicError> {
        self.song_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(page);
        let answer = *self
            .song_answer
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match answer {
            SongAnswer::Listed => Ok(self
                .song_catalog
                .iter()
                .skip(usize::try_from(page.offset()).unwrap_or(usize::MAX))
                .take(usize::from(page.size()).min(self.song_page_limit.unwrap_or(usize::MAX)))
                .cloned()
                .collect()),
            SongAnswer::Unreachable => Err(SubsonicError::Request(RequestError::Connection)),
            SongAnswer::Rejected => Err(SubsonicError::Server {
                code: ErrorCode::Generic,
                message: None,
            }),
        }
    }
}
