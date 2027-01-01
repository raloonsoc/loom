#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ServerFeature {
    Folders,
    Radio,
    Podcasts,
}

impl ServerFeature {
    pub const ALL: [Self; 3] = [Self::Folders, Self::Radio, Self::Podcasts];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Folders => "folders",
            Self::Radio => "radio",
            Self::Podcasts => "podcasts",
        }
    }
}
