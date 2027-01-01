use std::panic::resume_unwind;
use std::thread;

use loom_domain::{Album, ArtistId, ShuffleSeed, Track};
use loom_subsonic::{SongCount, SubsonicError};

use crate::MusicLibrary;

const ALBUMS_AT_ONCE: usize = 6;
const MIXED_ALBUMS: usize = 12;

pub(super) fn best_known(
    library: &dyn MusicLibrary,
    artist: &ArtistId,
    name: &str,
    count: SongCount,
) -> Result<Vec<Track>, SubsonicError> {
    match library.top_songs(name, count) {
        Ok(songs) if !songs.is_empty() => return Ok(songs),
        Ok(_) => {}
        Err(error) => tracing::warn!(%error, "could not load the top songs to play an artist"),
    }
    songs_of(library, &library.artist(artist)?.newest_first().albums)
}

pub(super) fn own_mix(
    library: &dyn MusicLibrary,
    artist: &ArtistId,
    count: SongCount,
    seed: ShuffleSeed,
) -> Result<Vec<Track>, SubsonicError> {
    let mut albums = library.artist(artist)?.albums;
    seed.shuffle(&mut albums);
    albums.truncate(MIXED_ALBUMS);
    let mut songs = songs_of(library, &albums)?;
    seed.shuffle(&mut songs);
    songs.truncate(count.get().into());
    Ok(songs)
}

fn songs_of(library: &dyn MusicLibrary, albums: &[Album]) -> Result<Vec<Track>, SubsonicError> {
    let mut songs = Vec::new();
    for some in albums.chunks(ALBUMS_AT_ONCE) {
        let details = thread::scope(|scope| {
            let requests: Vec<_> = some
                .iter()
                .map(|album| scope.spawn(|| library.album(&album.id)))
                .collect();
            requests
                .into_iter()
                .map(|request| request.join().unwrap_or_else(|panic| resume_unwind(panic)))
                .collect::<Vec<_>>()
        });
        for detail in details {
            songs.extend(detail?.tracks);
        }
    }
    Ok(songs)
}
