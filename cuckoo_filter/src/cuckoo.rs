use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hash};

const BUCKET_SIZE: usize = 4;
const MAX_KICKS: usize = 500;

/// A fingerprint. Zero is reserved to mean "empty slot".
type Fingerprint = u8;

const EMPTY: Fingerprint = 0;

/// An approximate-membership filter supporting insert, lookup and delete.
pub struct CuckooFilter<S = RandomState> {
    buckets: Vec<Fingerprint>,
    num_buckets: usize,
    len: usize,
    hasher_builder: S,
    rng: u64,
}

impl CuckooFilter<RandomState> {
    /// Create a filter sized to hold roughly `capacity` items, rounded up to the
    /// next power of two worth of buckets.
    pub fn new(capacity: usize) -> Self {
        Self::with_hasher(capacity, RandomState::new())
    }
}

impl<S: BuildHasher> CuckooFilter<S> {
    /// Create a filter with a caller-supplied hasher builder.
    pub fn with_hasher(capacity: usize, hasher_builder: S) -> Self {
        assert!(capacity > 0, "capacity must be greater than 0");

        // Power-of-two bucket count is what makes the alternate-index XOR trick reversible.
        let needed = capacity.div_ceil(BUCKET_SIZE).max(1);
        let num_buckets = needed.next_power_of_two();

        Self {
            buckets: vec![EMPTY; num_buckets * BUCKET_SIZE],
            num_buckets,
            len: 0,
            hasher_builder,
            rng: 0x2545F4914F6CDD1D,
        }
    }

    /// Insert an item. Returns `false` if the filter is too full to place it
    /// after `MAX_KICKS` relocations.
    pub fn insert<T: Hash>(&mut self, item: &T) -> bool {
        let (fp, i1) = self.fingerprint_and_index(item);
        let i2 = self.alt_index(i1, fp);

        if self.try_insert_into(i1, fp) || self.try_insert_into(i2, fp) {
            self.len += 1;
            return true;
        }

        let mut index = if self.next_rng() & 1 == 0 { i1 } else { i2 };
        let mut fp = fp;
        for _ in 0..MAX_KICKS {
            let slot = (self.next_rng() as usize) % BUCKET_SIZE;
            let pos = index * BUCKET_SIZE + slot;
            std::mem::swap(&mut fp, &mut self.buckets[pos]);

            index = self.alt_index(index, fp);
            if self.try_insert_into(index, fp) {
                self.len += 1;
                return true;
            }
        }

        false
    }

    /// Test whether `item` may be present. False positives are possible; false
    /// negatives are not.
    pub fn contains<T: Hash>(&self, item: &T) -> bool {
        let (fp, i1) = self.fingerprint_and_index(item);
        if self.bucket_contains(i1, fp) {
            return true;
        }
        let i2 = self.alt_index(i1, fp);
        self.bucket_contains(i2, fp)
    }

    /// Remove one copy of `item`. Only call this for items known to have been
    /// inserted, or a fingerprint collision may remove a different item.
    pub fn remove<T: Hash>(&mut self, item: &T) -> bool {
        let (fp, i1) = self.fingerprint_and_index(item);
        if self.remove_from(i1, fp) {
            self.len -= 1;
            return true;
        }
        let i2 = self.alt_index(i1, fp);
        if self.remove_from(i2, fp) {
            self.len -= 1;
            return true;
        }
        false
    }

    /// Number of items currently stored.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether the filter holds no items.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Total number of fingerprint slots.
    pub fn capacity(&self) -> usize {
        self.num_buckets * BUCKET_SIZE
    }

    /// Fraction of slots currently occupied, in `[0, 1]`.
    pub fn load_factor(&self) -> f64 {
        self.len as f64 / self.capacity() as f64
    }

    /// Remove every item.
    pub fn clear(&mut self) {
        for slot in &mut self.buckets {
            *slot = EMPTY;
        }
        self.len = 0;
    }

    fn fingerprint_and_index<T: Hash>(&self, item: &T) -> (Fingerprint, usize) {
        let h = self.hasher_builder.hash_one(item);
        let mut fp = (h >> 56) as Fingerprint;
        if fp == EMPTY {
            fp = 1;
        }
        let index = (h as usize) & (self.num_buckets - 1);
        (fp, index)
    }

    // i2 = i1 XOR hash(fp); XOR is its own inverse, so either candidate recovers the other.
    fn alt_index(&self, index: usize, fp: Fingerprint) -> usize {
        let fp_hash = self.hasher_builder.hash_one(fp) as usize;
        (index ^ fp_hash) & (self.num_buckets - 1)
    }

    fn bucket_slots(&self, index: usize) -> &[Fingerprint] {
        &self.buckets[index * BUCKET_SIZE..(index + 1) * BUCKET_SIZE]
    }

    fn bucket_contains(&self, index: usize, fp: Fingerprint) -> bool {
        self.bucket_slots(index).contains(&fp)
    }

    fn try_insert_into(&mut self, index: usize, fp: Fingerprint) -> bool {
        let start = index * BUCKET_SIZE;
        for slot in &mut self.buckets[start..start + BUCKET_SIZE] {
            if *slot == EMPTY {
                *slot = fp;
                return true;
            }
        }
        false
    }

    fn remove_from(&mut self, index: usize, fp: Fingerprint) -> bool {
        let start = index * BUCKET_SIZE;
        for slot in &mut self.buckets[start..start + BUCKET_SIZE] {
            if *slot == fp {
                *slot = EMPTY;
                return true;
            }
        }
        false
    }

    // xorshift64* — deterministic PRNG for victim selection only.
    fn next_rng(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inserted_items_are_found() {
        let mut filter = CuckooFilter::new(10_000);
        for i in 0..5_000 {
            assert!(filter.insert(&i), "insert of {i} failed");
        }
        for i in 0..5_000 {
            assert!(filter.contains(&i), "missing inserted item {i}");
        }
    }

    #[test]
    fn absent_item_usually_reports_absent() {
        let mut filter = CuckooFilter::new(1000);
        filter.insert(&"hello");
        filter.insert(&"world");
        assert!(filter.contains(&"hello"));
        assert!(filter.contains(&"world"));
        assert!(!filter.contains(&"definitely-not-present-xyz"));
    }

    #[test]
    fn remove_deletes_membership() {
        let mut filter = CuckooFilter::new(1000);
        filter.insert(&"apple");
        assert!(filter.contains(&"apple"));
        assert!(filter.remove(&"apple"));
        assert!(!filter.contains(&"apple"));
        assert!(!filter.remove(&"apple"));
    }

    #[test]
    fn len_and_empty_track_operations() {
        let mut filter = CuckooFilter::new(1000);
        assert!(filter.is_empty());
        assert_eq!(filter.len(), 0);
        filter.insert(&1);
        filter.insert(&2);
        assert_eq!(filter.len(), 2);
        filter.remove(&1);
        assert_eq!(filter.len(), 1);
        assert!(!filter.is_empty());
    }

    #[test]
    fn clear_resets_filter() {
        let mut filter = CuckooFilter::new(1000);
        filter.insert(&1);
        filter.insert(&2);
        filter.clear();
        assert!(filter.is_empty());
        assert!(!filter.contains(&1));
    }

    #[test]
    fn capacity_is_power_of_two_buckets() {
        let filter = CuckooFilter::new(1000);
        assert_eq!(filter.capacity(), 256 * BUCKET_SIZE);
    }

    #[test]
    fn duplicate_inserts_are_stored_separately() {
        let mut filter = CuckooFilter::new(1000);
        assert!(filter.insert(&"x"));
        assert!(filter.insert(&"x"));
        assert_eq!(filter.len(), 2);
        assert!(filter.remove(&"x"));
        assert!(filter.contains(&"x"));
    }

    #[test]
    fn false_positive_rate_is_low() {
        let n = 10_000usize;
        let mut filter = CuckooFilter::new(2 * n);
        for i in 0..n {
            filter.insert(&i);
        }
        let mut false_positives = 0;
        for i in n..(2 * n) {
            if filter.contains(&i) {
                false_positives += 1;
            }
        }
        let observed = false_positives as f64 / n as f64;
        assert!(observed < 0.05, "observed FP rate {observed} too high");
    }

    #[test]
    fn deterministic_with_fixed_hasher() {
        let state = RandomState::new();
        let mut a = CuckooFilter::with_hasher(1000, state.clone());
        let mut b = CuckooFilter::with_hasher(1000, state);
        a.insert(&"x");
        b.insert(&"x");
        assert_eq!(a.contains(&"x"), b.contains(&"x"));
    }
}
