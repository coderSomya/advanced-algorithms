//! A simple, dependency-free Bloom filter library.
//!
//! ```
//! use bloom_filter::BloomFilter;
//!
//! let mut filter = BloomFilter::new(1000, 0.01);
//! filter.insert(&"apple");
//! assert!(filter.contains(&"apple"));
//! assert!(!filter.contains(&"cherry"));
//! ```

pub mod bloom;

pub use bloom::BloomFilter;
