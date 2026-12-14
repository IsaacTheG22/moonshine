//! A size-class pool for ray tracing's per-call buffers (`LARP_RT_SCRATCH_POOL=1`, off by
//! default, unmeasured). A buffer goes back only through [`Back`], which `rt` drops after the
//! list that used it has been reset and every running submission has finished
//! (`host::retire`), so the pool never hands out a buffer the GPU may still use.
//!
//! The pool is generic over the item so its rules are tested without a device: classes are
//! powers of two from [`MIN_CLASS`], at most [`PER_CLASS`] idle items per class and
//! [`MAX_BYTES`] idle bytes in all (the high-water mark: a give over it drops the item),
//! and an item idle for more than [`IDLE_TICKS`] takes is dropped.

use std::collections::BTreeMap;

pub(crate) const MIN_CLASS: u64 = 256 << 10;
pub(crate) const PER_CLASS: usize = 2;
pub(crate) const MAX_BYTES: u64 = 256 << 20;
pub(crate) const IDLE_TICKS: u64 = 1800;

/// The class (bytes) a request of `size` is served from.
pub(crate) fn class_of(size: u64) -> u64 {
    size.max(MIN_CLASS).next_power_of_two()
}

pub(crate) struct Pool<T> {
    idle: BTreeMap<u64, Vec<(T, u64)>>,
    bytes: u64,
    tick: u64,
    /// Items taken from the pool, items made new (misses), items dropped by the limits.
    pub(crate) hits: u64,
    pub(crate) misses: u64,
    pub(crate) dropped: u64,
}

impl<T> Default for Pool<T> {
    fn default() -> Self {
        Self { idle: BTreeMap::new(), bytes: 0, tick: 0, hits: 0, misses: 0, dropped: 0 }
    }
}

impl<T> Pool<T> {
    /// An idle item of the class of `size`, else `None` (the caller makes one of
    /// [`class_of`] bytes). Also drops the items idle too long.
    pub(crate) fn take(&mut self, size: u64) -> Option<T> {
        self.tick += 1;
        self.trim();
        let class = class_of(size);
        let item = self.idle.get_mut(&class).and_then(Vec::pop);
        match item {
            Some((t, _)) => {
                self.bytes -= class;
                self.hits += 1;
                Some(t)
            }
            None => {
                self.misses += 1;
                None
            }
        }
    }

    /// Returns an item of class `class`; dropped (returned) if the limits are reached.
    pub(crate) fn give(&mut self, class: u64, item: T) -> Option<T> {
        let list = self.idle.entry(class).or_default();
        if list.len() >= PER_CLASS || self.bytes + class > MAX_BYTES {
            self.dropped += 1;
            return Some(item);
        }
        list.push((item, self.tick));
        self.bytes += class;
        None
    }

    fn trim(&mut self) {
        let tick = self.tick;
        for (class, list) in &mut self.idle {
            let before = list.len();
            list.retain(|(_, used)| tick - used <= IDLE_TICKS);
            let gone = (before - list.len()) as u64;
            self.bytes -= gone * class;
            self.dropped += gone;
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn idle_bytes(&self) -> u64 {
        self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_are_powers_of_two_from_the_minimum() {
        assert_eq!(class_of(1), MIN_CLASS);
        assert_eq!(class_of(MIN_CLASS), MIN_CLASS);
        assert_eq!(class_of(MIN_CLASS + 1), MIN_CLASS * 2);
        assert_eq!(class_of(3 << 20), 4 << 20);
    }

    #[test]
    fn a_given_item_is_taken_once_by_its_class() {
        let mut p = Pool::<u32>::default();
        assert_eq!(p.take(1 << 20), None);
        assert!(p.give(class_of(1 << 20), 7).is_none());
        assert_eq!(p.idle_bytes(), 1 << 20);
        assert_eq!(p.take(900_000), Some(7), "same class");
        assert_eq!(p.take(900_000), None);
        assert_eq!((p.hits, p.misses), (1, 2));
        assert_eq!(p.idle_bytes(), 0);
    }

    #[test]
    fn other_classes_are_not_served() {
        let mut p = Pool::<u32>::default();
        p.give(class_of(1 << 20), 1);
        assert_eq!(p.take(2 << 20), None);
    }

    #[test]
    fn per_class_and_byte_limits_drop() {
        let mut p = Pool::<u32>::default();
        let c = class_of(1 << 20);
        assert!(p.give(c, 1).is_none() && p.give(c, 2).is_none());
        assert_eq!(p.give(c, 3), Some(3));
        let big = class_of(MAX_BYTES);
        assert!(p.give(big, 9).is_some(), "over the byte high-water mark");
        assert_eq!(p.dropped, 2);
    }

    #[test]
    fn idle_items_are_trimmed() {
        let mut p = Pool::<u32>::default();
        p.give(class_of(1 << 20), 1);
        for _ in 0..IDLE_TICKS + 1 {
            assert_eq!(p.take(8 << 20), None);
        }
        assert_eq!(p.idle_bytes(), 0);
        assert_eq!(p.dropped, 1);
    }
}
