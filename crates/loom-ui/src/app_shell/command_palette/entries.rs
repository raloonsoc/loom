use loom_domain::{RankedResults, ResultKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Entry {
    Song(usize),
    Album(usize),
    Artist(usize),
}

impl Entry {
    pub(super) const fn kind(self) -> ResultKind {
        match self {
            Self::Song(_) => ResultKind::Song,
            Self::Album(_) => ResultKind::Album,
            Self::Artist(_) => ResultKind::Artist,
        }
    }
}

pub(super) fn entries(ranked: &RankedResults) -> Vec<Entry> {
    let skip = |kind| usize::from(ranked.top == Some(kind));
    let top = ranked.top.map(|kind| match kind {
        ResultKind::Song => Entry::Song(0),
        ResultKind::Album => Entry::Album(0),
        ResultKind::Artist => Entry::Artist(0),
    });
    let songs = (skip(ResultKind::Song)..ranked.tracks.len()).map(Entry::Song);
    let albums = (skip(ResultKind::Album)..ranked.albums.len()).map(Entry::Album);
    let artists = (skip(ResultKind::Artist)..ranked.artists.len()).map(Entry::Artist);
    top.into_iter()
        .chain(songs)
        .chain(albums)
        .chain(artists)
        .collect()
}

#[cfg(test)]
mod tests {
    use loom_domain::SearchQuery;

    use super::*;
    use crate::app_shell::test_support::FakeLibrary;

    #[test]
    fn the_top_result_comes_first_and_is_not_repeated_in_its_section() {
        let items = FakeLibrary::search_results();
        let query = SearchQuery::try_from("track 1");
        assert!(items.is_ok() && query.is_ok(), "the fixtures are valid");
        let (Ok(items), Ok(query)) = (items, query) else {
            return;
        };
        let counts = (items.tracks.len(), items.albums.len(), items.artists.len());

        let ranked = RankedResults::new(items, &query);
        let listed = entries(&ranked);

        assert_eq!(ranked.top, Some(ResultKind::Song));
        assert_eq!(listed.first(), Some(&Entry::Song(0)));
        assert_eq!(
            listed
                .iter()
                .filter(|entry| **entry == Entry::Song(0))
                .count(),
            1
        );
        assert_eq!(listed.len(), counts.0 + counts.1 + counts.2);
    }
}
