#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HomeShelf {
    RecentlyPlayed,
    RecentlyAdded,
    MostPlayed,
    HighestRated,
    Random,
    Starred,
}

impl HomeShelf {
    pub const ALL: [Self; 6] = [
        Self::RecentlyPlayed,
        Self::RecentlyAdded,
        Self::MostPlayed,
        Self::HighestRated,
        Self::Random,
        Self::Starred,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::RecentlyPlayed => "recently-played",
            Self::RecentlyAdded => "recently-added",
            Self::MostPlayed => "most-played",
            Self::HighestRated => "highest-rated",
            Self::Random => "random",
            Self::Starred => "starred",
        }
    }
}
