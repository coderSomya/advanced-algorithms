//! A simple, dependency-free Cuckoo filter library.
//!
//! Like a Bloom filter, a Cuckoo filter answers approximate set-membership
//! queries with a small chance of false positives and no false negatives — but
//! it also supports deletion.
//!
//! ```
//! use cuckoo_filter::CuckooFilter;
//!
//! let mut filter = CuckooFilter::new(1000);
//! filter.insert(&"apple");
//! assert!(filter.contains(&"apple"));
//! assert!(!filter.contains(&"cherry"));
//!
//! filter.remove(&"apple");
//! assert!(!filter.contains(&"apple"));
//! ```

pub mod cuckoo;

pub use cuckoo::CuckooFilter;
