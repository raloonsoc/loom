use loom_domain::{Album, AlbumId, CoverArtId, TrackId};
use rune::El;
use rune::tok::motion::REFLOW;

use super::Shell;
use super::library::PageId;

const KEY_PREFIX: &str = "cover-flight";
const NOW_PLAYING_AREA: &str = "now-playing";

#[derive(Debug, Clone)]
pub(super) struct CoverFlight {
    pub(super) key: String,
    pub(super) cover: Option<CoverArtId>,
    pub(super) title: String,
}

impl CoverFlight {
    pub(super) fn new(page: PageId, area: &str, position: usize, album: &Album) -> Self {
        Self {
            key: format!(
                "{KEY_PREFIX}/{}/{area}/{position}/{}",
                page.value(),
                album.id
            ),
            cover: album.cover_art.clone(),
            title: album.name.clone(),
        }
    }
}

pub(super) fn now_playing_key(track: &TrackId) -> String {
    format!("{KEY_PREFIX}/{NOW_PLAYING_AREA}/{track}")
}

pub(super) fn flying(cover: El, key: &str) -> El {
    cover.matched(key).matched_motion(REFLOW)
}

impl Shell {
    pub(super) fn open_album_from_cover(&mut self, album: AlbumId, flight: CoverFlight) {
        self.open_album(album);
        let Some(browser) = self.browser_mut() else {
            return;
        };
        if let Some(cover) = &flight.cover {
            browser.covers.request_colors(cover);
        }
        if let Some(page) = browser.album.as_mut() {
            page.fly_from(flight);
        }
    }
}
