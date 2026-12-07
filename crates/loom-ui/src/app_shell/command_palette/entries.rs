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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Filter {
    #[default]
    All,
    Songs,
    Albums,
    Artists,
}

impl Filter {
    pub(super) const ALL: [Self; 4] = [Self::All, Self::Songs, Self::Albums, Self::Artists];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Songs => "Songs",
            Self::Albums => "Albums",
            Self::Artists => "Artists",
        }
    }

    pub(super) const fn chip_id(self) -> &'static str {
        match self {
            Self::All => "palette-filter-all",
            Self::Songs => "palette-filter-songs",
            Self::Albums => "palette-filter-albums",
            Self::Artists => "palette-filter-artists",
        }
    }

    pub(super) const fn next(self) -> Self {
        match self {
            Self::All => Self::Songs,
            Self::Songs => Self::Albums,
            Self::Albums => Self::Artists,
            Self::Artists => Self::All,
        }
    }

    pub(super) const fn previous(self) -> Self {
        match self {
            Self::All => Self::Artists,
            Self::Songs => Self::All,
            Self::Albums => Self::Songs,
            Self::Artists => Self::Albums,
        }
    }
}

const ALL_SECTION_LIMIT: usize = 3;

fn section(
    kind: ResultKind,
    len: usize,
    ranked: &RankedResults,
    entry: fn(usize) -> Entry,
) -> impl Iterator<Item = Entry> {
    let first = usize::from(ranked.top == Some(kind));
    (first..len.min(first + ALL_SECTION_LIMIT)).map(entry)
}

pub(super) fn entries(ranked: &RankedResults, filter: Filter) -> Vec<Entry> {
    match filter {
        Filter::Songs => (0..ranked.tracks.len()).map(Entry::Song).collect(),
        Filter::Albums => (0..ranked.albums.len()).map(Entry::Album).collect(),
        Filter::Artists => (0..ranked.artists.len()).map(Entry::Artist).collect(),
        Filter::All => {
            let top = ranked.top.map(|kind| match kind {
                ResultKind::Song => Entry::Song(0),
                ResultKind::Album => Entry::Album(0),
                ResultKind::Artist => Entry::Artist(0),
            });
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
                .collect()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Section {
    Top,
    Kind(ResultKind),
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

pub(super) fn lines(ranked: &RankedResults, filter: Filter) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut section = None;
    for (position, entry) in entries(ranked, filter).into_iter().enumerate() {
        let top = position == 0 && filter == Filter::All && ranked.top.is_some();
        if top {
            lines.push(Line::Heading(Section::Top));
        } else if section != Some(entry.kind()) {
            section = Some(entry.kind());
            lines.push(Line::Heading(Section::Kind(entry.kind())));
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
    use crate::app_shell::test_support::FakeLibrary;

    #[test]
    fn the_top_result_comes_first_and_is_not_repeated_in_its_section() {
        let items = FakeLibrary::search_results();
        let query = SearchQuery::try_from("track 1");
        assert!(items.is_ok() && query.is_ok(), "the fixtures are valid");
        let (Ok(items), Ok(query)) = (items, query) else {
            return;
        };
        let ranked = RankedResults::new(items, &query);
        let listed = entries(&ranked, Filter::All);

        assert_eq!(ranked.top, Some(ResultKind::Song));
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
        let items = FakeLibrary::search_results();
        let query = SearchQuery::try_from("track");
        assert!(items.is_ok() && query.is_ok(), "the fixtures are valid");
        let (Ok(items), Ok(query)) = (items, query) else {
            return;
        };
        let songs = items.tracks.len();
        let ranked = RankedResults::new(items, &query);

        let all_songs = entries(&ranked, Filter::All)
            .into_iter()
            .filter(|entry| entry.kind() == ResultKind::Song)
            .count();
        let filtered = entries(&ranked, Filter::Songs);

        assert!(songs > ALL_SECTION_LIMIT + 1, "the fixture has many songs");
        assert_eq!(all_songs, ALL_SECTION_LIMIT + 1);
        assert_eq!(filtered.len(), songs);
        assert!(
            filtered
                .iter()
                .all(|entry| entry.kind() == ResultKind::Song)
        );
    }

    #[test]
    fn tab_order_cycles_through_every_filter_both_ways() {
        for filter in Filter::ALL {
            assert_eq!(filter.next().previous(), filter);
        }
        assert_eq!(Filter::All.next(), Filter::Songs);
        assert_eq!(Filter::All.previous(), Filter::Artists);
    }

    #[test]
    fn the_top_result_gets_its_own_heading_before_the_sections() {
        let items = FakeLibrary::search_results();
        let query = SearchQuery::try_from("track 2");
        assert!(items.is_ok() && query.is_ok(), "the fixtures are valid");
        let (Ok(items), Ok(query)) = (items, query) else {
            return;
        };
        let ranked = RankedResults::new(items, &query);

        let listed = lines(&ranked, Filter::All);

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
