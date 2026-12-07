use std::time::Duration;

use loom_domain::{Bookmark, TrackId};
use serde::Deserialize;

use super::SongPayload;
use crate::SubsonicError;

#[derive(Debug, Deserialize)]
pub(crate) struct BookmarksPayload {
    bookmarks: Option<Bookmarks>,
}

#[derive(Debug, Deserialize)]
struct Bookmarks {
    #[serde(default)]
    bookmark: Vec<BookmarkPayload>,
}

#[derive(Debug, Deserialize)]
struct BookmarkPayload {
    entry: SongPayload,
    position: u64,
}

impl BookmarksPayload {
    pub(crate) fn into_bookmarks(self) -> Result<Vec<Bookmark>, SubsonicError> {
        self.bookmarks
            .into_iter()
            .flat_map(|bookmarks| bookmarks.bookmark)
            .map(|bookmark| {
                Ok(Bookmark {
                    track: TrackId::try_from(bookmark.entry.id)?,
                    position: Duration::from_millis(bookmark.position),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use loom_domain::{Bookmark, TrackId};

    use super::BookmarksPayload;
    use crate::parse_response;

    const NAVIDROME: &str = include_str!("../../tests/fixtures/navidrome_get_bookmarks.json");
    const EMPTY: &str =
        r#"{"subsonic-response":{"status":"ok","version":"1.16.1","bookmarks":{}}}"#;
    const MIX: &str = "mix-1";
    const SAVED_AT: Duration = Duration::from_secs(2830);

    #[test]
    fn reads_the_saved_position_of_each_bookmarked_track() -> Result<(), Box<dyn std::error::Error>>
    {
        let bookmarks = parse_response::<BookmarksPayload>(NAVIDROME)?.into_bookmarks()?;

        assert_eq!(
            bookmarks,
            vec![Bookmark {
                track: TrackId::try_from(MIX)?,
                position: SAVED_AT,
            }]
        );
        Ok(())
    }

    #[test]
    fn a_server_without_bookmarks_lists_none() -> Result<(), Box<dyn std::error::Error>> {
        let bookmarks = parse_response::<BookmarksPayload>(EMPTY)?.into_bookmarks()?;

        assert_eq!(bookmarks, Vec::new());
        Ok(())
    }
}
