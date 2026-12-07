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
}
