use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use crate::scale::{brightness, Scale};

const DENSE_TRIPLET_LEN: usize = 1 << 24; // 16,777,216 entries (128 MiB of u64)

/// Default unique-key threshold at which [`TripletAccumulator`] promotes from a
/// sparse `HashMap<u32, u64>` to a fixed-size dense `Vec<u64>` of length 2^24.
pub const DEFAULT_TRIPLET_DENSE_THRESHOLD: usize = 2_000_000;

/// Summary statistics for consecutive 3-byte triplets without materializing
/// or sorting individual triplet entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TripletStats {
    /// Total number of input bytes processed.
    pub file_size: u64,
    /// Total number of distinct triplets with count > 0 across the entire input.
    pub unique_triplets: u64,
    /// Maximum triplet frequency across the entire input.
    pub max_count: u64,
}

/// Result of scanning consecutive 3-byte triplets across a byte stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TripletAnalysis {
    /// Non-zero `(triplet, count)` entries sorted descending by count, with
    /// ties broken deterministically by ascending triplet key `[b0, b1, b2]`.
    /// Truncated to `max_points` when `max_points > 0`.
    pub entries: Vec<([u8; 3], u64)>,
    /// Total number of input bytes processed.
    pub file_size: u64,
    /// Total number of distinct triplets with count > 0 across the entire input
    /// (before `max_points` truncation).
    pub unique_triplets: u64,
    /// Maximum triplet frequency across the entire input.
    pub max_count: u64,
}

#[derive(Debug, Clone)]
enum TripletStorage {
    Sparse(HashMap<u32, u64>),
    Dense(Vec<u64>),
}

/// Streaming single-pass accumulator for 3D byte-triplet frequency analysis.
///
/// Uses a sparse `HashMap<u32, u64>` with compact 24-bit packed keys for small
/// or structured inputs, and automatically promotes to a flat dense `Vec<u64>`
/// of length `16_777_216` (128 MiB) once unique keys exceed the threshold so
/// high-entropy files never cause unbounded hash-table growth.
#[derive(Debug, Clone)]
pub struct TripletAccumulator {
    storage: TripletStorage,
    dense_threshold: usize,
    file_size: u64,
    carry: [u8; 2],
    carry_len: u8,
}

impl Default for TripletAccumulator {
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
fn pack_key(b0: u8, b1: u8, b2: u8) -> u32 {
    ((b0 as u32) << 16) | ((b1 as u32) << 8) | (b2 as u32)
}

#[inline]
fn unpack_key(key: u32) -> [u8; 3] {
    [
        ((key >> 16) & 0xFF) as u8,
        ((key >> 8) & 0xFF) as u8,
        (key & 0xFF) as u8,
    ]
}

/// Max-heap wrapper ordering the *worst* entry (lowest count, then highest key)
/// at the top of a [`BinaryHeap`] so we can keep the top-K entries in O(K) RAM.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
struct WorstFirst {
    key: u32,
    count: u64,
}

impl Ord for WorstFirst {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .count
            .cmp(&self.count)
            .then_with(|| self.key.cmp(&other.key))
    }
}

impl PartialOrd for WorstFirst {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl TripletAccumulator {
    /// Create a new triplet accumulator with [`DEFAULT_TRIPLET_DENSE_THRESHOLD`].
    pub fn new() -> Self {
        Self::with_dense_threshold(DEFAULT_TRIPLET_DENSE_THRESHOLD)
    }

    /// Create a new triplet accumulator that promotes from sparse to dense
    /// storage once the number of unique triplets exceeds `dense_threshold`.
    pub fn with_dense_threshold(dense_threshold: usize) -> Self {
        Self {
            storage: TripletStorage::Sparse(HashMap::new()),
            dense_threshold,
            file_size: 0,
            carry: [0; 2],
            carry_len: 0,
        }
    }

    /// Returns `true` if the accumulator has promoted to flat dense storage.
    pub fn is_dense(&self) -> bool {
        matches!(self.storage, TripletStorage::Dense(_))
    }

    fn promote_to_dense(&mut self) {
        let TripletStorage::Sparse(map) =
            std::mem::replace(&mut self.storage, TripletStorage::Dense(Vec::new()))
        else {
            return;
        };

        let mut dense = vec![0u64; DENSE_TRIPLET_LEN];
        for (key, count) in map {
            dense[key as usize] = count;
        }
        self.storage = TripletStorage::Dense(dense);
    }

    /// Feed the next chunk of bytes into the accumulator, preserving up to
    /// 2 bytes of carry across chunk boundaries.
    pub fn push(&mut self, chunk: &[u8]) {
        if chunk.is_empty() {
            return;
        }
        self.file_size += chunk.len() as u64;

        let mut idx = 0usize;
        let (mut b0, mut b1) = match self.carry_len {
            0 => {
                if chunk.len() == 1 {
                    self.carry[0] = chunk[0];
                    self.carry_len = 1;
                    return;
                }
                idx = 2;
                (chunk[0], chunk[1])
            }
            1 => {
                idx = 1;
                (self.carry[0], chunk[0])
            }
            _ => (self.carry[0], self.carry[1]),
        };

        let tail = &chunk[idx..];
        if !tail.is_empty() {
            let mut pos = 0usize;

            if let TripletStorage::Sparse(ref mut map) = self.storage {
                let threshold = self.dense_threshold;
                let mut should_promote = false;
                while pos < tail.len() {
                    let b2 = tail[pos];
                    let key = pack_key(b0, b1, b2);
                    *map.entry(key).or_insert(0) += 1;
                    b0 = b1;
                    b1 = b2;
                    pos += 1;
                    if map.len() > threshold {
                        should_promote = true;
                        break;
                    }
                }
                if should_promote {
                    self.promote_to_dense();
                }
            }

            if pos < tail.len() {
                if let TripletStorage::Dense(ref mut dense) = self.storage {
                    let table = &mut dense[..DENSE_TRIPLET_LEN];
                    for &b2 in &tail[pos..] {
                        let key = pack_key(b0, b1, b2) as usize;
                        table[key] += 1;
                        b0 = b1;
                        b1 = b2;
                    }
                }
            }
        }

        self.carry[0] = b0;
        self.carry[1] = b1;
        self.carry_len = 2;
    }

    /// Finalize the accumulation, returning entries sorted descending by count
    /// (tie-broken by ascending triplet key) and truncated to `max_points` if
    /// `max_points > 0`.
    pub fn finish(self, max_points: usize) -> TripletAnalysis {
        let mut unique_triplets = 0u64;
        let mut max_count = 0u64;

        let entries: Vec<([u8; 3], u64)> = match self.storage {
            TripletStorage::Sparse(map) => {
                unique_triplets = map.len() as u64;
                let mut items: Vec<(u32, u64)> = Vec::with_capacity(map.len());
                for (key, count) in map {
                    if count > max_count {
                        max_count = count;
                    }
                    items.push((key, count));
                }

                let cmp_desc =
                    |a: &(u32, u64), b: &(u32, u64)| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0));

                if max_points > 0 && items.len() > max_points {
                    items.select_nth_unstable_by(max_points, cmp_desc);
                    items.truncate(max_points);
                }
                items.sort_unstable_by(cmp_desc);

                items.into_iter().map(|(k, c)| (unpack_key(k), c)).collect()
            }
            TripletStorage::Dense(dense) => {
                if max_points == 0 || max_points >= DENSE_TRIPLET_LEN {
                    let mut items: Vec<(u32, u64)> = Vec::new();
                    for (key, &count) in dense.iter().enumerate() {
                        if count > 0 {
                            unique_triplets += 1;
                            if count > max_count {
                                max_count = count;
                            }
                            items.push((key as u32, count));
                        }
                    }
                    items.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                    items.into_iter().map(|(k, c)| (unpack_key(k), c)).collect()
                } else {
                    // Grow on demand rather than eagerly reserving `max_points`,
                    // avoiding OOM when a large upper bound is passed for sparse data.
                    let mut heap: BinaryHeap<WorstFirst> = BinaryHeap::new();
                    for (key, &count) in dense.iter().enumerate() {
                        if count == 0 {
                            continue;
                        }
                        unique_triplets += 1;
                        if count > max_count {
                            max_count = count;
                        }
                        let candidate = WorstFirst {
                            key: key as u32,
                            count,
                        };
                        if heap.len() < max_points {
                            heap.push(candidate);
                        } else if let Some(mut top) = heap.peek_mut() {
                            if candidate < *top {
                                *top = candidate;
                            }
                        }
                    }

                    let mut items: Vec<WorstFirst> = heap.into_vec();
                    items.sort_unstable_by(|a, b| {
                        b.count.cmp(&a.count).then_with(|| a.key.cmp(&b.key))
                    });
                    items
                        .into_iter()
                        .map(|e| (unpack_key(e.key), e.count))
                        .collect()
                }
            }
        };

        TripletAnalysis {
            entries,
            file_size: self.file_size,
            unique_triplets,
            max_count,
        }
    }

    /// Finalize the accumulation and return only summary statistics without
    /// allocating or sorting individual triplet entries.
    pub fn finish_stats(self) -> TripletStats {
        let (unique_triplets, max_count) = match self.storage {
            TripletStorage::Sparse(map) => {
                let unique = map.len() as u64;
                let max = map.into_values().max().unwrap_or(0);
                (unique, max)
            }
            TripletStorage::Dense(dense) => {
                let mut unique = 0u64;
                let mut max = 0u64;
                for count in dense {
                    if count > 0 {
                        unique += 1;
                        if count > max {
                            max = count;
                        }
                    }
                }
                (unique, max)
            }
        };

        TripletStats {
            file_size: self.file_size,
            unique_triplets,
            max_count,
        }
    }
}

/// Analyze consecutive byte triplets in a single in-memory byte slice.
pub fn analyze_triplets(data: &[u8], max_points: usize) -> TripletAnalysis {
    let mut acc = TripletAccumulator::new();
    acc.push(data);
    acc.finish(max_points)
}

/// Compute only summary statistics for consecutive byte triplets without
/// extracting or sorting individual entries.
pub fn analyze_triplet_stats(data: &[u8]) -> TripletStats {
    let mut acc = TripletAccumulator::new();
    acc.push(data);
    acc.finish_stats()
}

/// Pack a [`TripletAnalysis`] into `[x, y, z, brightness_0_to_1, ...]` floats
/// ready for WebGL / Three.js rendering.
pub fn pack_triplets_f32(analysis: &TripletAnalysis, scale: Scale) -> Vec<f32> {
    let mut result = Vec::with_capacity(analysis.entries.len() * 4);
    for &(key, count) in &analysis.entries {
        let b = brightness(count, analysis.max_count, scale) as f32 / 255.0;
        result.push(key[0] as f32);
        result.push(key[1] as f32);
        result.push(key[2] as f32);
        result.push(b);
    }
    result
}
