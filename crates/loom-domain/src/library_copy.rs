use std::collections::HashMap;

use jiff::civil::Date;

use crate::home_shelf::HomeShelf;
use crate::library::{Album, Artist};
use crate::playlist::Playlist;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dated<T> {
    pub day: Date,
    pub value: T,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryCopy {
    pub albums: Option<Vec<Album>>,
    pub artists: Option<Vec<Artist>>,
    pub playlists: Option<Vec<Playlist>>,
    pub shelves: HashMap<HomeShelf, Dated<Vec<Album>>>,
    pub featured: Option<Dated<Album>>,
}
