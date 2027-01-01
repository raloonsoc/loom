use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use loom_domain::{AlbumId, Track};

#[derive(Debug, Default, PartialEq, Eq)]
pub(in crate::shell) struct Catalog {
    songs: Vec<Arc<Track>>,
    albums: HashMap<AlbumId, Vec<Arc<Track>>>,
}

impl Catalog {
    pub(in crate::shell) fn new(songs: Vec<Arc<Track>>) -> Self {
        let mut listed = HashSet::with_capacity(songs.len());
        let mut albums: HashMap<AlbumId, Vec<Arc<Track>>> = HashMap::new();
        for song in &songs {
            if let Some(album) = &song.album_id
                && listed.insert(&song.id)
            {
                albums
                    .entry(album.clone())
                    .or_default()
                    .push(Arc::clone(song));
            }
        }
        for songs in albums.values_mut() {
            songs.sort_by(|first, second| {
                (first.disc_number, first.track_number, &first.title).cmp(&(
                    second.disc_number,
                    second.track_number,
                    &second.title,
                ))
            });
        }
        Self { songs, albums }
    }

    pub(in crate::shell) fn is_empty(&self) -> bool {
        self.songs.is_empty()
    }

    pub(in crate::shell) fn songs(&self) -> &[Arc<Track>] {
        &self.songs
    }

    pub(in crate::shell) fn tracks(&self) -> impl Iterator<Item = &Track> {
        self.songs.iter().map(AsRef::as_ref)
    }

    pub(super) fn whole_album(&self, album: &AlbumId, count: u32) -> Option<&[Arc<Track>]> {
        self.albums
            .get(album)
            .filter(|songs| u32::try_from(songs.len()) == Ok(count))
            .map(Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::FakeLibrary;
    use crate::shell::test_support::require_fixture;

    fn songs() -> (AlbumId, Vec<Arc<Track>>) {
        let album = require_fixture(AlbumId::try_from("album-1").ok());
        let songs = require_fixture(FakeLibrary::tracks(&album).ok());
        (album, songs.into_iter().map(Arc::new).collect())
    }

    #[test]
    fn an_album_is_given_in_its_own_order_and_each_song_once() {
        let (album, songs) = songs();
        let mut listed = songs.clone();
        listed.reverse();
        listed.extend(songs.iter().take(2).map(Arc::clone));
        let count = u32::try_from(songs.len()).unwrap_or_default();

        let catalog = Catalog::new(listed);

        assert_eq!(catalog.whole_album(&album, count), Some(songs.as_slice()));
    }

    #[test]
    fn an_album_with_only_some_of_its_songs_is_not_given() {
        let (album, mut songs) = songs();
        let count = u32::try_from(songs.len()).unwrap_or_default();
        songs.pop();

        assert_eq!(Catalog::new(songs).whole_album(&album, count), None);
    }
}
