use std::collections::HashMap;
use std::num::{NonZeroU16, NonZeroU32};

use loom_domain::CoverArtId;

const STANDARD_SIDE: NonZeroU16 = match NonZeroU16::new(400) {
    Some(side) => side,
    None => NonZeroU16::MIN,
};
pub(super) const LARGE_SIDE: NonZeroU16 = match NonZeroU16::new(1200) {
    Some(side) => side,
    None => NonZeroU16::MIN,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum CoverSize {
    Standard,
    Large,
}

impl CoverSize {
    pub(super) const fn side(self) -> NonZeroU16 {
        match self {
            Self::Standard => STANDARD_SIDE,
            Self::Large => LARGE_SIDE,
        }
    }

    pub(super) fn requested(self) -> NonZeroU32 {
        self.side().into()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct SizedCover {
    pub(super) id: CoverArtId,
    pub(super) size: CoverSize,
}

impl SizedCover {
    pub(super) fn standard(id: CoverArtId) -> Self {
        Self {
            id,
            size: CoverSize::Standard,
        }
    }

    pub(super) fn large(id: CoverArtId) -> Self {
        Self {
            id,
            size: CoverSize::Large,
        }
    }
}

pub(super) struct BySize<V> {
    standard: HashMap<CoverArtId, V>,
    large: HashMap<CoverArtId, V>,
}

impl<V> BySize<V> {
    pub(super) fn new() -> Self {
        Self {
            standard: HashMap::new(),
            large: HashMap::new(),
        }
    }

    pub(super) fn of(&self, size: CoverSize) -> &HashMap<CoverArtId, V> {
        match size {
            CoverSize::Standard => &self.standard,
            CoverSize::Large => &self.large,
        }
    }

    pub(super) fn of_mut(&mut self, size: CoverSize) -> &mut HashMap<CoverArtId, V> {
        match size {
            CoverSize::Standard => &mut self.standard,
            CoverSize::Large => &mut self.large,
        }
    }

    pub(super) fn get(&self, cover: &SizedCover) -> Option<&V> {
        self.of(cover.size).get(&cover.id)
    }

    pub(super) fn get_mut(&mut self, cover: &SizedCover) -> Option<&mut V> {
        self.of_mut(cover.size).get_mut(&cover.id)
    }

    pub(super) fn insert(&mut self, cover: SizedCover, value: V) {
        self.of_mut(cover.size).insert(cover.id, value);
    }

    pub(super) fn remove(&mut self, cover: &SizedCover) {
        self.of_mut(cover.size).remove(&cover.id);
    }
}
