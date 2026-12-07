use std::borrow::Cow;

use loom_domain::{AlbumSort, HomeShelf, YearRange};
use thiserror::Error;

pub const MAX_PAGE_SIZE: u16 = 500;

pub(crate) const GENRE_PARAM: &str = "genre";
const FROM_YEAR_PARAM: &str = "fromYear";
const TO_YEAR_PARAM: &str = "toYear";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlbumListType {
    Random,
    Newest,
    Highest,
    Frequent,
    Recent,
    AlphabeticalByName,
    AlphabeticalByArtist,
    Starred,
    ByGenre(String),
    ByYear(YearRange),
}

impl AlbumListType {
    pub(crate) const fn wire_name(&self) -> &'static str {
        match self {
            Self::Random => "random",
            Self::Newest => "newest",
            Self::Highest => "highest",
            Self::Frequent => "frequent",
            Self::Recent => "recent",
            Self::AlphabeticalByName => "alphabeticalByName",
            Self::AlphabeticalByArtist => "alphabeticalByArtist",
            Self::Starred => "starred",
            Self::ByGenre(_) => "byGenre",
            Self::ByYear(_) => "byYear",
        }
    }

    pub(crate) fn filter_parameters(&self) -> Vec<(&'static str, Cow<'_, str>)> {
        match self {
            Self::ByGenre(genre) => vec![(GENRE_PARAM, Cow::Borrowed(genre.as_str()))],
            Self::ByYear(range) => year_range_parameters(*range).into(),
            Self::Random
            | Self::Newest
            | Self::Highest
            | Self::Frequent
            | Self::Recent
            | Self::AlphabeticalByName
            | Self::AlphabeticalByArtist
            | Self::Starred => Vec::new(),
        }
    }
}

pub(crate) fn year_range_parameters<'a>(range: YearRange) -> [(&'static str, Cow<'a, str>); 2] {
    [
        (FROM_YEAR_PARAM, Cow::Owned(range.from().to_string())),
        (TO_YEAR_PARAM, Cow::Owned(range.to().to_string())),
    ]
}

impl From<AlbumSort> for AlbumListType {
    fn from(sort: AlbumSort) -> Self {
        match sort {
            AlbumSort::Title => Self::AlphabeticalByName,
            AlbumSort::Artist => Self::AlphabeticalByArtist,
            AlbumSort::RecentlyAdded => Self::Newest,
            AlbumSort::MostPlayed => Self::Frequent,
            AlbumSort::RecentlyPlayed => Self::Recent,
        }
    }
}

impl From<HomeShelf> for AlbumListType {
    fn from(shelf: HomeShelf) -> Self {
        match shelf {
            HomeShelf::RecentlyPlayed => Self::Recent,
            HomeShelf::RecentlyAdded => Self::Newest,
            HomeShelf::MostPlayed => Self::Frequent,
            HomeShelf::HighestRated => Self::Highest,
            HomeShelf::Random => Self::Random,
            HomeShelf::Starred => Self::Starred,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    pub(crate) size: u16,
    pub(crate) offset: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PageError {
    #[error("page size must be at least 1")]
    Empty,
    #[error("page size must not exceed {MAX_PAGE_SIZE}")]
    TooLarge,
}

impl Page {
    /// # Errors
    ///
    /// Returns [`PageError::Empty`] when `size` is zero and
    /// [`PageError::TooLarge`] when it exceeds [`MAX_PAGE_SIZE`].
    pub const fn new(size: u16, offset: u32) -> Result<Self, PageError> {
        if size == 0 {
            return Err(PageError::Empty);
        }
        if size > MAX_PAGE_SIZE {
            return Err(PageError::TooLarge);
        }

        Ok(Self { size, offset })
    }

    #[must_use]
    pub const fn size(self) -> u16 {
        self.size
    }

    #[must_use]
    pub const fn offset(self) -> u32 {
        self.offset
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchPages {
    pub artists: Page,
    pub albums: Page,
    pub tracks: Page,
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use loom_domain::{AlbumSort, YearRange};

    use super::{AlbumListType, MAX_PAGE_SIZE, Page, PageError};

    const NAMED_TYPES: [(AlbumListType, &str); 10] = [
        (AlbumListType::Random, "random"),
        (AlbumListType::Newest, "newest"),
        (AlbumListType::Highest, "highest"),
        (AlbumListType::Frequent, "frequent"),
        (AlbumListType::Recent, "recent"),
        (AlbumListType::AlphabeticalByName, "alphabeticalByName"),
        (AlbumListType::AlphabeticalByArtist, "alphabeticalByArtist"),
        (AlbumListType::Starred, "starred"),
        (AlbumListType::ByGenre(String::new()), "byGenre"),
        (AlbumListType::ByYear(YearRange::new(1970, 1979)), "byYear"),
    ];

    #[test]
    fn maps_every_list_type_to_its_wire_name() {
        for (list_type, wire_name) in NAMED_TYPES {
            assert_eq!(list_type.wire_name(), wire_name);
        }
    }

    #[test]
    fn sends_no_filter_parameters_for_unfiltered_list_types() {
        for (list_type, _) in &NAMED_TYPES[..8] {
            assert_eq!(
                list_type.filter_parameters(),
                Vec::<(&str, Cow<str>)>::new()
            );
        }
    }

    #[test]
    fn asks_the_server_for_each_album_sort() {
        let requested = AlbumSort::ALL.map(AlbumListType::from);

        assert_eq!(
            requested,
            [
                AlbumListType::AlphabeticalByName,
                AlbumListType::AlphabeticalByArtist,
                AlbumListType::Newest,
                AlbumListType::Frequent,
                AlbumListType::Recent,
            ]
        );
    }

    #[test]
    fn rejects_a_zero_page_size() {
        assert_eq!(Page::new(0, 0), Err(PageError::Empty));
    }

    #[test]
    fn rejects_a_page_size_above_the_subsonic_maximum() {
        assert_eq!(Page::new(MAX_PAGE_SIZE + 1, 0), Err(PageError::TooLarge));
    }

    #[test]
    fn accepts_the_page_size_bounds() -> Result<(), PageError> {
        assert_eq!(Page::new(1, 0)?.size, 1);
        assert_eq!(Page::new(MAX_PAGE_SIZE, 0)?.size, MAX_PAGE_SIZE);

        Ok(())
    }

    #[test]
    fn keeps_the_offset_unchanged() -> Result<(), PageError> {
        assert_eq!(Page::new(50, 400)?.offset, 400);

        Ok(())
    }
}
