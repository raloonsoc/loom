use loom_domain::Decade;
use loom_subsonic::AlbumListType;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlbumFilter {
    Genre(String),
    Decade(Decade),
}

impl AlbumFilter {
    #[must_use]
    pub fn title(&self) -> String {
        match self {
            Self::Genre(name) => name.clone(),
            Self::Decade(decade) => decade.to_string(),
        }
    }
}

impl From<&AlbumFilter> for AlbumListType {
    fn from(filter: &AlbumFilter) -> Self {
        match filter {
            AlbumFilter::Genre(name) => Self::ByGenre(name.clone()),
            AlbumFilter::Decade(decade) => Self::ByYear(decade.years()),
        }
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::{Decade, YearRange};
    use loom_subsonic::AlbumListType;

    use super::AlbumFilter;

    #[test]
    fn a_genre_filter_asks_for_albums_by_genre() {
        let filter = AlbumFilter::Genre("Folk".to_owned());

        assert_eq!(
            AlbumListType::from(&filter),
            AlbumListType::ByGenre("Folk".to_owned())
        );
        assert_eq!(filter.title(), "Folk");
    }

    #[test]
    fn a_decade_filter_asks_for_its_ten_years() {
        let filter = AlbumFilter::Decade(Decade::containing(1975));

        assert_eq!(
            AlbumListType::from(&filter),
            AlbumListType::ByYear(YearRange::new(1970, 1979))
        );
        assert_eq!(filter.title(), "1970s");
    }
}
