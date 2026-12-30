//! Per-process resource accounting for single-unit requests.
use alloc::{collections::BTreeMap, vec::Vec};
type Key = (bool, usize);
#[derive(Default)]
pub(crate) struct Detector {
    pub enabled: bool,
    available: BTreeMap<Key, usize>,
    allocated: BTreeMap<usize, BTreeMap<Key, usize>>,
    waiting: BTreeMap<usize, Key>,
}
impl Detector {
    pub fn register(&mut self, key: Key, units: usize) {
        self.available.insert(key, units);
    }
    // Only the pending request is speculative; allocation happens after wakeup.
    pub fn request(&mut self, tid: usize, key: Key) -> bool {
        self.waiting.insert(tid, key);
        if !self.enabled || self.available.get(&key).copied().unwrap_or(0) > 0 {
            return true;
        }
        let mut work = self.available.clone();
        let mut pending: Vec<_> = self.allocated.iter().collect();
        loop {
            let before = pending.len();
            pending.retain(|(id, row)| {
                if let Some(want) = self.waiting.get(id) {
                    if work.get(want).copied().unwrap_or(0) == 0 {
                        return true;
                    }
                }
                for (resource, units) in row.iter() {
                    *work.entry(*resource).or_default() += *units;
                }
                false
            });
            if before == pending.len() {
                break;
            }
        }
        if pending.is_empty() {
            true
        } else {
            self.waiting.remove(&tid);
            false
        }
    }
    pub fn acquired(&mut self, tid: usize, key: Key) {
        self.waiting.remove(&tid);
        let free = self.available.entry(key).or_default();
        *free = free.saturating_sub(1);
        *self
            .allocated
            .entry(tid)
            .or_default()
            .entry(key)
            .or_default() += 1;
    }
    pub fn release(&mut self, tid: usize, key: Key) {
        if let Some(row) = self.allocated.get_mut(&tid) {
            if let Some(count) = row.get_mut(&key) {
                *count -= 1;
                if *count == 0 {
                    row.remove(&key);
                }
            }
            if row.is_empty() {
                self.allocated.remove(&tid);
            }
        }
        *self.available.entry(key).or_default() += 1;
    }
}
