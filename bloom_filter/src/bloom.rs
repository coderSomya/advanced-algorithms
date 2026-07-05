//! A simple, dependency-free Bloom filter.

use std::hash::{BuildHasher, Hash, Hasher};
use std::collections::hash_map::RandomState;

pub struct BloomFilter<S = RandomState> {
    bits: Vec<u64>,
    num_bits: usize,
    num_hashes: u32,
    len: usize,
    hasher_builder: S,
}

impl BloomFilter<RandomState> {
    pub fn new(expected_items: usize, false_positive_rate: f64) -> Self {
        Self::with_hasher(expected_items, false_positive_rate, RandomState::new())
    }
}

impl<S: BuildHasher> BloomFilter<S> {
    pub fn with_hasher(expected_items: usize, false_positive_rate: f64, hasher_builder: S) -> Self {
        assert!(expected_items > 0, "expected_items must be greater than 0");
        assert!(
            false_positive_rate > 0.0 && false_positive_rate < 1.0,
            "false_positive_rate must be in the open interval (0, 1)"
        );

        let num_bits = Self::optimal_num_bits(expected_items, false_positive_rate);
        let num_hashes = Self::optimal_num_hashes(num_bits, expected_items);
        let num_words = num_bits.div_ceil(64);

        Self {
            bits: vec![0u64; num_words],
            num_bits,
            num_hashes,
            len: 0,
            hasher_builder,
        }
    }

    fn optimal_num_bits(expected_items: usize, false_positive_rate: f64) -> usize {
        let n = expected_items as f64;
        let ln2_sq = std::f64::consts::LN_2 * std::f64::consts::LN_2;
        let bits = -(n * false_positive_rate.ln()) / ln2_sq;
        (bits.ceil() as usize).max(1)
    }

    fn optimal_num_hashes(num_bits: usize, expected_items: usize) -> u32 {
        let k = (num_bits as f64 / expected_items as f64) * std::f64::consts::LN_2;
        (k.round() as u32).max(1)
    }

    pub fn insert<T: Hash>(&mut self, item: &T) {
        let (h1, h2) = self.base_hashes(item);
        for i in 0..self.num_hashes {
            let bit = self.bit_index(h1, h2, i);
            self.set_bit(bit);
        }
        self.len += 1;
    }

    pub fn contains<T: Hash>(&self, item: &T) -> bool {
        let (h1, h2) = self.base_hashes(item);
        (0..self.num_hashes).all(|i| {
            let bit = self.bit_index(h1, h2, i);
            self.get_bit(bit)
        })
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn num_bits(&self) -> usize {
        self.num_bits
    }

    pub fn num_hashes(&self) -> u32 {
        self.num_hashes
    }

    pub fn estimated_false_positive_rate(&self) -> f64 {
        let k = self.num_hashes as f64;
        let n = self.len as f64;
        let m = self.num_bits as f64;
        (1.0 - (-k * n / m).exp()).powf(k)
    }

    pub fn clear(&mut self) {
        for word in &mut self.bits {
            *word = 0;
        }
        self.len = 0;
    }

    // Two base hashes; the k derived indices come from h1 + i*h2 (Kirsch–Mitzenmacher).
    fn base_hashes<T: Hash>(&self, item: &T) -> (u64, u64) {
        let h1 = self.hasher_builder.hash_one(item);

        let mut hasher2 = self.hasher_builder.build_hasher();
        0x9E3779B97F4A7C15u64.hash(&mut hasher2);
        item.hash(&mut hasher2);
        let h2 = hasher2.finish();

        (h1, h2)
    }

    fn bit_index(&self, h1: u64, h2: u64, i: u32) -> usize {
        let combined = h1.wrapping_add((i as u64).wrapping_mul(h2));
        (combined % self.num_bits as u64) as usize
    }

    fn set_bit(&mut self, bit: usize) {
        let word = bit / 64;
        let offset = bit % 64;
        self.bits[word] |= 1u64 << offset;
    }

    fn get_bit(&self, bit: usize) -> bool {
        let word = bit / 64;
        let offset = bit % 64;
        (self.bits[word] >> offset) & 1 == 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inserted_items_are_found() {
        let mut filter = BloomFilter::new(1000, 0.01);
        for i in 0..1000 {
            filter.insert(&i);
        }
        for i in 0..1000 {
            assert!(filter.contains(&i), "missing inserted item {i}");
        }
    }

    #[test]
    fn absent_item_usually_reports_absent() {
        let mut filter = BloomFilter::new(1000, 0.01);
        filter.insert(&"hello");
        filter.insert(&"world");
        assert!(filter.contains(&"hello"));
        assert!(filter.contains(&"world"));
        assert!(!filter.contains(&"definitely-not-present-xyz"));
    }

    #[test]
    fn false_positive_rate_within_bounds() {
        let n = 10_000usize;
        let target = 0.01;
        let mut filter = BloomFilter::new(n, target);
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
        assert!(
            observed < target * 3.0,
            "observed FP rate {observed} exceeded 3x the target {target}"
        );
    }

    #[test]
    fn empty_and_len_track_inserts() {
        let mut filter = BloomFilter::new(100, 0.01);
        assert!(filter.is_empty());
        assert_eq!(filter.len(), 0);
        filter.insert(&42);
        assert!(!filter.is_empty());
        assert_eq!(filter.len(), 1);
    }

    #[test]
    fn clear_resets_filter() {
        let mut filter = BloomFilter::new(100, 0.01);
        filter.insert(&1);
        filter.insert(&2);
        assert!(!filter.is_empty());
        filter.clear();
        assert!(filter.is_empty());
        assert!(!filter.contains(&1));
    }

    #[test]
    fn sizing_matches_formulas() {
        let filter = BloomFilter::new(1000, 0.01);
        assert_eq!(filter.num_hashes(), 7);
        assert!(filter.num_bits() >= 9000 && filter.num_bits() <= 10_000);
    }

    #[test]
    fn deterministic_with_fixed_hasher() {
        use std::collections::hash_map::RandomState;
        let state = RandomState::new();
        let mut a = BloomFilter::with_hasher(100, 0.01, state.clone());
        let mut b = BloomFilter::with_hasher(100, 0.01, state);
        a.insert(&"x");
        b.insert(&"x");
        assert_eq!(a.contains(&"x"), b.contains(&"x"));
    }
}
