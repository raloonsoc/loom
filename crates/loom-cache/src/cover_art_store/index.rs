use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use loom_domain::ServerId;

const ROOM_DIVISOR: u64 = 10;

#[derive(Debug, Clone, Copy)]
pub(super) struct Entry {
    pub(super) size: u64,
    pub(super) checked: SystemTime,
}

#[derive(Default)]
pub(super) struct Index {
    covers: HashMap<PathBuf, Entry>,
    total: u64,
    signed_out: HashSet<ServerId>,
}

impl Index {
    pub(super) fn add_found(&mut self, found: HashMap<PathBuf, Entry>) {
        for (path, entry) in found {
            self.insert(path, entry);
        }
    }

    pub(super) fn get(&self, path: &Path) -> Option<Entry> {
        self.covers.get(path).copied()
    }

    pub(super) fn insert(&mut self, path: PathBuf, entry: Entry) {
        self.total += entry.size;
        if let Some(replaced) = self.covers.insert(path, entry) {
            self.total = self.total.saturating_sub(replaced.size);
        }
    }

    pub(super) fn remove(&mut self, path: &Path) {
        if let Some(removed) = self.covers.remove(path) {
            self.total = self.total.saturating_sub(removed.size);
        }
    }

    pub(super) fn confirm(&mut self, path: &Path, now: SystemTime) {
        if let Some(entry) = self.covers.get_mut(path) {
            entry.checked = now;
        }
    }

    pub(super) fn make_room(&mut self, capacity: u64, keep: &Path) -> Vec<PathBuf> {
        if self.total <= capacity {
            return Vec::new();
        }
        let target = capacity - capacity / ROOM_DIVISOR;
        let mut oldest: Vec<(PathBuf, Entry)> = self
            .covers
            .iter()
            .filter(|(path, _)| *path != keep)
            .map(|(path, entry)| (path.clone(), *entry))
            .collect();
        oldest.sort_unstable_by_key(|(_, entry)| entry.checked);
        let mut evicted = Vec::new();
        for (path, _) in oldest {
            if self.total <= target {
                break;
            }
            self.remove(&path);
            evicted.push(path);
        }
        evicted
    }

    pub(super) fn is_signed_out(&self, server: &ServerId) -> bool {
        self.signed_out.contains(server)
    }

    pub(super) fn sign_out(&mut self, server: &ServerId, folder: &Path) {
        self.signed_out.insert(server.clone());
        self.covers.retain(|path, _| !path.starts_with(folder));
        self.total = self.covers.values().map(|entry| entry.size).sum();
    }
}
