use loom_cache::LyricsMatch;
use loom_domain::{RankedResults, ResultKind};

const ALL_SECTION_LIMIT: usize = 3;

#[derive(PartialEq, Eq)]
pub(super) struct Found {
    pub(super) ranked: RankedResults,
    pub(super) lyrics: Vec<LyricsMatch>,
}

impl Found {
    pub(super) fn is_empty(&self) -> bool {
        self.ranked.is_empty() && self.lyrics.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Entry {
    Song(usize),
    Album(usize),
    Artist(usize),
    Lyrics(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Section {
    Top,
    Kind(ResultKind),
    Lyrics,
}

impl Entry {
    pub(super) const fn section(self) -> Section {
        match self {
            Self::Song(_) => Section::Kind(ResultKind::Song),
            Self::Album(_) => Section::Kind(ResultKind::Album),
            Self::Artist(_) => Section::Kind(ResultKind::Artist),
            Self::Lyrics(_) => Section::Lyrics,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Filter {
    #[default]
    All,
    Songs,
    Albums,
    Artists,
    Lyrics,
}

impl Filter {
    pub(super) const ALL: [Self; 5] = [
        Self::All,
        Self::Songs,
        Self::Albums,
        Self::Artists,
        Self::Lyrics,
    ];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Songs => "Songs",
            Self::Albums => "Albums",
            Self::Artists => "Artists",
            Self::Lyrics => "Lyrics",
        }
    }

    pub(super) const fn chip_id(self) -> &'static str {
        match self {
            Self::All => "palette-filter-all",
            Self::Songs => "palette-filter-songs",
            Self::Albums => "palette-filter-albums",
            Self::Artists => "palette-filter-artists",
            Self::Lyrics => "palette-filter-lyrics",
        }
    }

    pub(super) fn offered(self, found: Option<&Found>) -> bool {
        self != Self::Lyrics || found.is_some_and(|found| !found.lyrics.is_empty())
    }

    const fn after(self) -> Self {
        match self {
            Self::All => Self::Songs,
            Self::Songs => Self::Albums,
            Self::Albums => Self::Artists,
            Self::Artists => Self::Lyrics,
            Self::Lyrics => Self::All,
        }
    }

    const fn before(self) -> Self {
        match self {
            Self::All => Self::Lyrics,
            Self::Songs => Self::All,
            Self::Albums => Self::Songs,
            Self::Artists => Self::Albums,
            Self::Lyrics => Self::Artists,
        }
    }

    pub(super) fn next(self, found: Option<&Found>) -> Self {
        let next = self.after();
        if next.offered(found) {
            next
        } else {
            next.after()
        }
    }

    pub(super) fn previous(self, found: Option<&Found>) -> Self {
        let previous = self.before();
        if previous.offered(found) {
            previous
        } else {
            previous.before()
        }
    }
}

fn section(
    kind: ResultKind,
    len: usize,
    ranked: &RankedResults,
    entry: fn(usize) -> Entry,
) -> impl Iterator<Item = Entry> {
    let first = usize::from(ranked.top == Some(kind));
    (first..len.min(first + ALL_SECTION_LIMIT)).map(entry)
}

pub(super) fn entries(found: &Found, filter: Filter) -> Vec<Entry> {
    let ranked = &found.ranked;
    match filter {
        Filter::Songs => (0..ranked.tracks.len()).map(Entry::Song).collect(),
        Filter::Albums => (0..ranked.albums.len()).map(Entry::Album).collect(),
        Filter::Artists => (0..ranked.artists.len()).map(Entry::Artist).collect(),
        Filter::Lyrics => (0..found.lyrics.len()).map(Entry::Lyrics).collect(),
        Filter::All => {
            let top = ranked.top.map(|kind| match kind {
                ResultKind::Song => Entry::Song(0),
                ResultKind::Album => Entry::Album(0),
                ResultKind::Artist => Entry::Artist(0),
            });
            let lyrics = (0..found.lyrics.len().min(ALL_SECTION_LIMIT)).map(Entry::Lyrics);
            top.into_iter()
                .chain(section(
                    ResultKind::Song,
                    ranked.tracks.len(),
                    ranked,
                    Entry::Song,
                ))
                .chain(section(
                    ResultKind::Album,
                    ranked.albums.len(),
                    ranked,
                    Entry::Album,
                ))
                .chain(section(
                    ResultKind::Artist,
                    ranked.artists.len(),
                    ranked,
                    Entry::Artist,
                ))
                .chain(lyrics)
                .collect()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Line {
    Heading(Section),
    Row {
        entry: Entry,
        top: bool,
        position: usize,
    },
}

pub(super) fn lines(found: &Found, filter: Filter) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut section = None;
    for (position, entry) in entries(found, filter).into_iter().enumerate() {
        let top = position == 0 && filter == Filter::All && found.ranked.top.is_some();
        if top {
            lines.push(Line::Heading(Section::Top));
        } else if section != Some(entry.section()) {
            section = Some(entry.section());
            lines.push(Line::Heading(entry.section()));
        }
        lines.push(Line::Row {
            entry,
            top,
            position,
        });
    }
    lines
}

#[cfg(test)]
mod tests {
    use loom_domain::SearchQuery;

    use super::*;
    use crate::fixtures::FakeLibrary;

    fn found(query: &str) -> Option<Found> {
        let items = FakeLibrary::search_results().ok()?;
        let query = SearchQuery::try_from(query).ok()?;
        Some(Found {
            ranked: RankedResults::new(items, &query),
            lyrics: Vec::new(),
        })
    }

    #[test]
    fn the_top_result_comes_first_and_is_not_repeated_in_its_section() {
        let found = found("track 1");
        assert!(found.is_some(), "the fixtures are valid");
        let Some(found) = found else { return };

        let listed = entries(&found, Filter::All);

        assert_eq!(found.ranked.top, Some(ResultKind::Song));
        assert_eq!(listed.first(), Some(&Entry::Song(0)));
        assert_eq!(
            listed
                .iter()
                .filter(|entry| **entry == Entry::Song(0))
                .count(),
            1
        );
    }

    #[test]
    fn all_shows_a_few_rows_per_kind_and_a_kind_filter_shows_them_all() {
        let found = found("track");
        assert!(found.is_some(), "the fixtures are valid");
        let Some(found) = found else { return };
        let songs = found.ranked.tracks.len();
        let is_song = |entry: &Entry| entry.section() == Section::Kind(ResultKind::Song);

        let all_songs = entries(&found, Filter::All)
            .iter()
            .filter(|entry| is_song(entry))
            .count();
        let filtered = entries(&found, Filter::Songs);

        assert!(songs > ALL_SECTION_LIMIT + 1, "the fixture has many songs");
        assert_eq!(all_songs, ALL_SECTION_LIMIT + 1);
        assert_eq!(filtered.len(), songs);
        assert!(filtered.iter().all(is_song));
    }

    #[test]
    fn tab_skips_the_lyrics_chip_until_lyrics_match() {
        let found = found("track");
        assert!(found.is_some(), "the fixtures are valid");
        let Some(found) = found else { return };

        assert_eq!(Filter::All.next(Some(&found)), Filter::Songs);
        assert_eq!(Filter::Artists.next(Some(&found)), Filter::All);
        assert_eq!(Filter::All.previous(Some(&found)), Filter::Artists);
        for filter in Filter::ALL
            .into_iter()
            .filter(|filter| *filter != Filter::Lyrics)
        {
            assert_eq!(filter.next(None).previous(None), filter);
        }
    }

    #[test]
    fn the_top_result_gets_its_own_heading_before_the_sections() {
        let found = found("track 2");
        assert!(found.is_some(), "the fixtures are valid");
        let Some(found) = found else { return };

        let listed = lines(&found, Filter::All);

        assert_eq!(
            listed.get(..3),
            Some(
                &[
                    Line::Heading(Section::Top),
                    Line::Row {
                        entry: Entry::Song(0),
                        top: true,
                        position: 0,
                    },
                    Line::Heading(Section::Kind(ResultKind::Song)),
                ][..]
            )
        );
    }
}
