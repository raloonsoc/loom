use loom_domain::LibraryCopy;

use super::{AlbumLoad, Browser};
use crate::shell::sidebar::LibraryView;

impl Browser {
    pub(super) fn restore(&mut self, copy: LibraryCopy) {
        let LibraryCopy {
            albums,
            artists,
            playlists,
            shelves,
            featured,
            offered,
        } = copy;
        self.extras.restore(offered);
        self.home.restore(shelves, featured);
        if let Some(cover) = self.home.featured_cover() {
            self.covers.request_colors(cover);
        }
        if let Some(artists) = artists {
            self.artists.restore(artists);
        }
        if let Some(playlists) = playlists {
            self.playlists.restore(playlists);
        }
        let list = self
            .views
            .get_mut(LibraryView::Albums)
            .and_then(|page| page.albums.as_mut());
        if let Some((list, albums)) = list.zip(albums) {
            list.restore(albums);
            self.albums_settled();
        }
    }

    pub(super) fn albums_settled(&mut self) {
        self.sync_decades();
        let list = self
            .views
            .get(LibraryView::Albums)
            .and_then(|page| page.albums.as_ref())
            .filter(|list| list.load == AlbumLoad::Complete);
        if let Some(list) = list {
            self.home.show_albums(&list.albums);
        }
    }
}
