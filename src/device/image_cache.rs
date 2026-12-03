//! Caches encoded key images and remembers what each key currently shows,
//! so identical images are neither re-encoded nor re-sent.

use std::collections::{HashMap, VecDeque, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};

pub type ImageHash = u64;

pub fn hash_pixels(width: u32, height: u32, pixels: &[u8]) -> ImageHash {
    let mut h = DefaultHasher::new();
    (width, height).hash(&mut h);
    pixels.hash(&mut h);
    h.finish()
}

#[derive(Debug)]
pub struct ImageCache {
    capacity: usize,
    encoded: HashMap<ImageHash, std::sync::Arc<Vec<u8>>>,
    order: VecDeque<ImageHash>,
    on_device: Vec<Option<ImageHash>>,
}

impl ImageCache {
    pub fn new(keys: usize, capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            encoded: HashMap::new(),
            order: VecDeque::new(),
            on_device: vec![None; keys],
        }
    }

    /// Encoded bytes for `hash`, encoding with `encode` on a miss.
    pub fn get_or_encode(
        &mut self,
        hash: ImageHash,
        encode: impl FnOnce() -> Vec<u8>,
    ) -> std::sync::Arc<Vec<u8>> {
        if let Some(v) = self.encoded.get(&hash) {
            let v = v.clone();
            self.touch(hash);
            return v;
        }
        let v = std::sync::Arc::new(encode());
        self.encoded.insert(hash, v.clone());
        self.order.push_back(hash);
        while self.order.len() > self.capacity {
            if let Some(old) = self.order.pop_front() {
                self.encoded.remove(&old);
            }
        }
        v
    }

    fn touch(&mut self, hash: ImageHash) {
        if let Some(pos) = self.order.iter().position(|h| *h == hash) {
            self.order.remove(pos);
            self.order.push_back(hash);
        }
    }

    /// True if `key` already shows `hash`.
    pub fn is_on_device(&self, key: usize, hash: ImageHash) -> bool {
        self.on_device.get(key).copied().flatten() == Some(hash)
    }

    pub fn mark_on_device(&mut self, key: usize, hash: ImageHash) {
        if let Some(slot) = self.on_device.get_mut(key) {
            *slot = Some(hash);
        }
    }

    /// Forget what the device shows (after reconnect/reset). Encoded data is kept.
    pub fn invalidate_device(&mut self) {
        self.on_device.iter_mut().for_each(|s| *s = None);
    }

    pub fn len(&self) -> usize {
        self.encoded.len()
    }

    pub fn is_empty(&self) -> bool {
        self.encoded.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_once_and_evicts_lru() {
        let mut c = ImageCache::new(15, 2);
        let mut calls = 0;
        c.get_or_encode(1, || { calls += 1; vec![1] });
        c.get_or_encode(1, || { calls += 1; vec![1] });
        assert_eq!(calls, 1);
        c.get_or_encode(2, || vec![2]);
        c.get_or_encode(1, || vec![1]); // touch 1 → 2 is oldest
        c.get_or_encode(3, || vec![3]);
        assert_eq!(c.len(), 2);
        let mut miss = false;
        c.get_or_encode(2, || { miss = true; vec![2] });
        assert!(miss);
    }

    #[test]
    fn device_state() {
        let mut c = ImageCache::new(3, 8);
        assert!(!c.is_on_device(0, 5));
        c.mark_on_device(0, 5);
        assert!(c.is_on_device(0, 5));
        c.invalidate_device();
        assert!(!c.is_on_device(0, 5));
        c.mark_on_device(99, 1); // out of range is ignored
    }
}
