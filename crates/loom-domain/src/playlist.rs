use std::time::Duration;

use crate::id::{CoverArtId, PlaylistId};
use crate::library::Track;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PlaylistVisibility {
    #[default]
    Private,
    Public,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playlist {
    pub id: PlaylistId,
    pub name: String,
    pub owner: Option<String>,
    pub comment: Option<String>,
    pub track_count: u32,
    pub duration: Duration,
    pub cover_art: Option<CoverArtId>,
    pub visibility: PlaylistVisibility,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistDetail {
    pub playlist: Playlist,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PlaylistSort {
    #[default]
    PlaylistOrder,
    NewestFirst,
}

impl PlaylistSort {
    pub const ALL: [Self; 2] = [Self::PlaylistOrder, Self::NewestFirst];

    #[must_use]
    pub const fn position(self, shown: usize, count: usize) -> Option<usize> {
        if shown >= count {
            return None;
        }
        Some(match self {
            Self::PlaylistOrder => shown,
            Self::NewestFirst => count - 1 - shown,
        })
    }

    #[must_use]
    pub fn arrange<T>(self, mut songs: Vec<T>) -> Vec<T> {
        if self == Self::NewestFirst {
            songs.reverse();
        }
        songs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_songs_are_the_last_ones_of_the_playlist() {
        let songs = vec!["first", "second", "third"];

        assert_eq!(
            PlaylistSort::NewestFirst.arrange(songs.clone()),
            ["third", "second", "first"]
        );
        assert_eq!(PlaylistSort::PlaylistOrder.arrange(songs.clone()), songs);
    }

    #[test]
    fn every_shown_song_knows_its_position_in_the_playlist() {
        let songs: Vec<usize> = (0..5).collect();
        for sort in PlaylistSort::ALL {
            for (shown, song) in sort.arrange(songs.clone()).into_iter().enumerate() {
                assert_eq!(sort.position(shown, songs.len()), Some(song), "{sort}");
            }
            assert_eq!(sort.position(songs.len(), songs.len()), None);
            assert_eq!(sort.position(0, 0), None);
        }
    }
}
