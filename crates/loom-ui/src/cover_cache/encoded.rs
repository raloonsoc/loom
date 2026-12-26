use std::collections::HashMap;
use std::sync::Arc;

use loom_domain::CoverArtId;

struct Encoded {
    bytes: Arc<[u8]>,
    used: u64,
}

pub(super) struct EncodedCovers {
    covers: HashMap<CoverArtId, Encoded>,
    budget: usize,
    bytes: usize,
    access: u64,
}

impl EncodedCovers {
    pub(super) fn new(budget: usize) -> Self {
        Self {
            covers: HashMap::new(),
            budget,
            bytes: 0,
            access: 0,
        }
    }

    pub(super) fn get(&mut self, id: &CoverArtId) -> Option<Arc<[u8]>> {
        self.access += 1;
        let cover = self.covers.get_mut(id)?;
        cover.used = self.access;
        Some(Arc::clone(&cover.bytes))
    }

    pub(super) fn contains(&self, id: &CoverArtId) -> bool {
        self.covers.contains_key(id)
    }

    pub(super) fn insert(&mut self, id: &CoverArtId, bytes: Arc<[u8]>) {
        self.remove(id);
        if bytes.len() > self.budget {
            return;
        }
        while self.bytes + bytes.len() > self.budget {
            let Some(oldest) = self.least_recently_used() else {
                return;
            };
            self.remove(&oldest);
        }
        self.access += 1;
        self.bytes += bytes.len();
        self.covers.insert(
            id.clone(),
            Encoded {
                bytes,
                used: self.access,
            },
        );
    }

    fn remove(&mut self, id: &CoverArtId) {
        if let Some(cover) = self.covers.remove(id) {
            self.bytes -= cover.bytes.len();
        }
    }

    fn least_recently_used(&self) -> Option<CoverArtId> {
        self.covers
            .iter()
            .min_by_key(|(_, cover)| cover.used)
            .map(|(id, _)| id.clone())
    }
}

#[cfg(test)]
mod tests;
