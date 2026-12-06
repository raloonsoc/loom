use loom_domain::AlbumSort;
use thiserror::Error;

pub const MAX_PAGE_SIZE: u16 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlbumListType {
    Random,
    Newest,
    Highest,
    Frequent,
    Recent,
    AlphabeticalByName,
    AlphabeticalByArtist,
    Starred,
}

impl AlbumListType {
    pub(crate) const fn wire_name(self) -> &'static str {
        match self {
            Self::Random => "random",
            Self::Newest => "newest",
            Self::Highest => "highest",
            Self::Frequent => "frequent",
            Self::Recent => "recent",
            Self::AlphabeticalByName => "alphabeticalByName",
            Self::AlphabeticalByArtist => "alphabeticalByArtist",
            Self::Starred => "starred",
        }
    }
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
    use loom_domain::AlbumSort;

    use super::{AlbumListType, MAX_PAGE_SIZE, Page, PageError};

    const NAMED_TYPES: [(AlbumListType, &str); 8] = [
        (AlbumListType::Random, "random"),
        (AlbumListType::Newest, "newest"),
        (AlbumListType::Highest, "highest"),
        (AlbumListType::Frequent, "frequent"),
        (AlbumListType::Recent, "recent"),
        (AlbumListType::AlphabeticalByName, "alphabeticalByName"),
        (AlbumListType::AlphabeticalByArtist, "alphabeticalByArtist"),
        (AlbumListType::Starred, "starred"),
    ];

    #[test]
    fn maps_every_list_type_to_its_wire_name() {
        for (list_type, wire_name) in NAMED_TYPES {
            assert_eq!(list_type.wire_name(), wire_name);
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
