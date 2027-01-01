use std::collections::HashMap;
use std::sync::Arc;

use super::size::SizedCover;

struct Encoded {
    bytes: Arc<[u8]>,
    used: u64,
}

pub(super) struct EncodedCovers {
    covers: HashMap<SizedCover, Encoded>,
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

    pub(super) fn get(&mut self, cover: &SizedCover) -> Option<Arc<[u8]>> {
        self.access += 1;
        let encoded = self.covers.get_mut(cover)?;
        encoded.used = self.access;
        Some(Arc::clone(&encoded.bytes))
    }

    pub(super) fn contains(&self, cover: &SizedCover) -> bool {
        self.covers.contains_key(cover)
    }

    pub(super) fn insert(&mut self, cover: &SizedCover, bytes: Arc<[u8]>) {
        self.remove(cover);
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
            cover.clone(),
            Encoded {
                bytes,
                used: self.access,
            },
        );
    }

    fn remove(&mut self, cover: &SizedCover) {
        if let Some(encoded) = self.covers.remove(cover) {
            self.bytes -= encoded.bytes.len();
        }
    }

    fn least_recently_used(&self) -> Option<SizedCover> {
        self.covers
            .iter()
            .min_by_key(|(_, encoded)| encoded.used)
            .map(|(cover, _)| cover.clone())
    }
}

#[cfg(test)]
mod tests;
