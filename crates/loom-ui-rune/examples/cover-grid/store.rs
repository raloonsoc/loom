use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use rune::{Image, ImageCache, ImageId};

use crate::COVER_RETAIN_LIMIT;

pub(super) fn decode_target_px(cover_pt: f32, scale: f32) -> f32 {
    (cover_pt * scale).ceil()
}

fn same_target(left: f32, right: f32) -> bool {
    left.total_cmp(&right).is_eq()
}

fn cover_key(index: usize) -> ImageId {
    let mut key = ImageId::default();
    for (slot, byte) in key.iter_mut().zip(index.to_le_bytes()) {
        *slot = byte;
    }
    key
}

struct CoverSlot {
    image: Image,
    target_px: f32,
}

pub(super) struct CoverStore {
    entries: HashMap<usize, CoverSlot>,
    order: Vec<usize>,
    visible: HashSet<usize>,
    retiring: HashMap<usize, Image>,
    fetches: usize,
}

impl CoverStore {
    pub(super) fn new() -> Self {
        Self {
            entries: HashMap::new(),
            order: Vec::new(),
            visible: HashSet::new(),
            retiring: HashMap::new(),
            fetches: 0,
        }
    }

    pub(super) fn load(
        &mut self,
        cover_pt: f32,
        scale: f32,
        wanted: &[usize],
        visible: &HashSet<usize>,
        cache: &ImageCache,
        bank: &[Arc<[u8]>],
    ) -> bool {
        if !cover_pt.is_finite() || cover_pt <= 0.0 || bank.is_empty() {
            return false;
        }
        let target_px = decode_target_px(cover_pt, scale);
        self.visible.clone_from(visible);
        let mut changed = false;
        for &cover in wanted {
            if cover >= bank.len() {
                continue;
            }
            let current = self.entries.get(&cover).map(|slot| slot.target_px);
            match current {
                None => {
                    let image = fetch_cover(cache, bank, cover, cover_pt, scale);
                    self.entries.insert(cover, CoverSlot { image, target_px });
                    self.order.push(cover);
                    self.fetches += 1;
                    changed = true;
                }
                Some(existing) if same_target(existing, target_px) => self.touch(cover),
                Some(_) => {
                    if let Some(slot) = self.entries.get(&cover)
                        && slot.image.size().is_some()
                    {
                        self.retiring.insert(cover, slot.image.clone());
                    }
                    let image = fetch_cover(cache, bank, cover, cover_pt, scale);
                    if let Some(slot) = self.entries.get_mut(&cover) {
                        slot.image = image;
                        slot.target_px = target_px;
                    }
                    self.touch(cover);
                    self.fetches += 1;
                    changed = true;
                }
            }
        }
        self.enforce_limit();
        changed
    }

    pub(super) fn prune_retiring(&mut self) -> bool {
        let before = self.retiring.len();
        let entries = &self.entries;
        self.retiring.retain(|cover, _| {
            entries
                .get(cover)
                .is_some_and(|slot| slot.image.size().is_none())
        });
        self.retiring.len() != before
    }

    pub(super) fn image(&self, cover: usize) -> Option<&Image> {
        self.entries.get(&cover).map(|slot| &slot.image)
    }

    pub(super) fn fallback_image(&self, cover: usize) -> Option<&Image> {
        self.retiring.get(&cover)
    }

    fn capacity(&self) -> usize {
        COVER_RETAIN_LIMIT.max(self.visible.len())
    }

    fn touch(&mut self, cover: usize) {
        if let Some(position) = self.order.iter().position(|&entry| entry == cover) {
            self.order.remove(position);
        }
        self.order.push(cover);
    }

    fn enforce_limit(&mut self) {
        while self.entries.len() > self.capacity() {
            let oldest = self
                .order
                .iter()
                .copied()
                .find(|cover| !self.visible.contains(cover));
            let Some(cover) = oldest else {
                break;
            };
            self.order.retain(|&entry| entry != cover);
            self.entries.remove(&cover);
            self.retiring.remove(&cover);
        }
    }

    #[cfg(test)]
    pub(super) fn retained_len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(test)]
    pub(super) fn retained_capacity(&self) -> usize {
        self.capacity()
    }

    #[cfg(test)]
    pub(super) fn retained_contains(&self, cover: usize) -> bool {
        self.entries.contains_key(&cover)
    }

    #[cfg(test)]
    pub(super) fn target_px(&self, cover: usize) -> Option<f32> {
        self.entries.get(&cover).map(|slot| slot.target_px)
    }

    #[cfg(test)]
    pub(super) fn fetches(&self) -> usize {
        self.fetches
    }

    #[cfg(test)]
    pub(super) fn retained_covers(&self) -> Vec<usize> {
        self.entries.keys().copied().collect()
    }
}

fn fetch_cover(
    cache: &ImageCache,
    bank: &[Arc<[u8]>],
    cover: usize,
    cover_pt: f32,
    scale: f32,
) -> Image {
    let bytes = Arc::clone(&bank[cover]);
    cache.fetch_keyed_scaled(cover_key(cover), cover_pt, scale, move |_| Ok(bytes))
}
