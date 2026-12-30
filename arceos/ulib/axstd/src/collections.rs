//! Allocation-backed collections for no_std applications.
pub use alloc::collections::*;
use alloc::vec::Vec;
use core::hash::{Hash, Hasher};

// FNV-1a is deterministic and needs no entropy source in early boot.
struct Fnv(u64);
impl Hasher for Fnv {
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ byte as u64).wrapping_mul(0x100000001b3);
        }
    }
    fn finish(&self) -> u64 {
        self.0
    }
}

/// A hash table with separate chaining and power-of-two bucket counts.
pub struct HashMap<K, V> {
    buckets: Vec<Vec<(K, V)>>,
    len: usize,
}
impl<K, V> Default for HashMap<K, V> {
    fn default() -> Self {
        Self {
            buckets: Vec::new(),
            len: 0,
        }
    }
}
impl<K: Eq + Hash, V> HashMap<K, V> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    fn index(key: &K, count: usize) -> usize {
        let mut h = Fnv(0xcbf29ce484222325);
        key.hash(&mut h);
        (h.finish() as usize) & (count - 1)
    }
    fn grow(&mut self) {
        let n = (self.buckets.len() * 2).max(8);
        let mut buckets = Vec::with_capacity(n);
        buckets.resize_with(n, Vec::new);
        for (k, v) in self.buckets.drain(..).flatten() {
            buckets[Self::index(&k, n)].push((k, v));
        }
        self.buckets = buckets;
    }
    /// Replace a matching key or insert a new entry.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        if self.len * 4 >= self.buckets.len() * 3 {
            self.grow();
        }
        let i = Self::index(&key, self.buckets.len());
        let bucket = &mut self.buckets[i];
        if let Some((_, old)) = bucket.iter_mut().find(|(k, _)| k == &key) {
            return Some(core::mem::replace(old, value));
        }
        bucket.push((key, value));
        self.len += 1;
        None
    }
    pub fn get(&self, key: &K) -> Option<&V> {
        if self.is_empty() {
            return None;
        }
        self.buckets[Self::index(key, self.buckets.len())]
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.buckets.iter().flatten().map(|(k, v)| (k, v))
    }
}
