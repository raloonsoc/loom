use std::sync::Arc;

use loom_domain::{PlaylistDetail, PlaylistId};
use loom_subsonic::SubsonicError;

use super::{KnownPlaylist, shared};
use crate::shell::library::Browser;
use crate::shell::playlist_page::sort;
use crate::{MusicLibrary, PlaylistSorts};

pub(in crate::shell) struct PlaylistSource {
    library: Arc<dyn MusicLibrary>,
    sorts: Arc<dyn PlaylistSorts>,
}

impl From<&Browser> for PlaylistSource {
    fn from(browser: &Browser) -> Self {
        Self {
            library: Arc::clone(&browser.library),
            sorts: Arc::clone(&browser.playlist_sorts),
        }
    }
}

impl PlaylistSource {
    pub(in crate::shell) fn read(
        &self,
        playlist: &PlaylistId,
    ) -> Result<(PlaylistDetail, KnownPlaylist), SubsonicError> {
        let detail = self.library.playlist(playlist)?;
        let songs = shared(&detail.tracks);
        let order = sort::saved(&*self.sorts, playlist);
        Ok((detail, KnownPlaylist { songs, order }))
    }
}
