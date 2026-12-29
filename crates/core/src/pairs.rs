use crate::scale::{brightness, Scale};

const PAIR_GRID_LEN: usize = 256 * 256;

/// Result of scanning consecutive 2-byte pairs across a byte stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairAnalysis {
    /// Flat row-major 256x256 frequency grid (`grid[y * 256 + x]`), where
    /// `x` is the first byte and `y` is the second byte of each pair.
    pub grid: Vec<u64>,
    /// Total number of input bytes processed.
    pub file_size: u64,
    /// Number of distinct `(x, y)` pairs with count > 0.
    pub unique_pairs: u64,
    /// Maximum count across all `(x, y)` pairs.
    pub max_count: u64,
}

/// Streaming single-pass accumulator for 2D byte-pair frequency analysis.
#[derive(Debug, Clone)]
pub struct PairAccumulator {
    grid: Vec<u64>,
    file_size: u64,
    last_byte: Option<u8>,
}

impl Default for PairAccumulator {
    fn default() -> Self {
        Self::new()
    }
}

impl PairAccumulator {
    /// Create a new empty pair accumulator.
    pub fn new() -> Self {
        Self {
            grid: vec![0u64; PAIR_GRID_LEN],
            file_size: 0,
            last_byte: None,
        }
    }

    /// Feed the next chunk of bytes into the accumulator, preserving the
    /// 1-byte carry across chunk boundaries.
    pub fn push(&mut self, chunk: &[u8]) {
        if chunk.is_empty() {
            return;
        }
        self.file_size += chunk.len() as u64;

        let grid: &mut [u64; PAIR_GRID_LEN] = self
            .grid
            .as_mut_slice()
            .try_into()
            .expect("pair grid always has 65536 elements");

        let mut iter = chunk.iter().copied();
        let mut prev = match self.last_byte {
            Some(p) => p,
            None => iter.next().expect("chunk is non-empty"),
        };

        for b in iter {
            let idx = ((b as usize) << 8) | (prev as usize);
            grid[idx] += 1;
            prev = b;
        }

        self.last_byte = Some(prev);
    }

    /// Finalize the accumulation and compute summary statistics.
    pub fn finish(self) -> PairAnalysis {
        let mut unique_pairs = 0u64;
        let mut max_count = 0u64;
        for &count in &self.grid {
            if count > 0 {
                unique_pairs += 1;
                if count > max_count {
                    max_count = count;
                }
            }
        }

        PairAnalysis {
            grid: self.grid,
            file_size: self.file_size,
            unique_pairs,
            max_count,
        }
    }
}

/// Analyze consecutive byte pairs in a single in-memory byte slice.
pub fn analyze_pairs(data: &[u8]) -> PairAnalysis {
    let mut acc = PairAccumulator::new();
    acc.push(data);
    acc.finish()
}

/// Render a [`PairAnalysis`] to a 256x256 RGBA pixel buffer (`256 * 256 * 4` bytes).
pub fn render_pairs_rgba(analysis: &PairAnalysis, scale: Scale) -> Vec<u8> {
    let mut pixels = vec![0u8; PAIR_GRID_LEN * 4];
    for i in 0..PAIR_GRID_LEN {
        let count = analysis.grid.get(i).copied().unwrap_or(0);
        let v = brightness(count, analysis.max_count, scale);
        let base = i * 4;
        pixels[base] = v;
        pixels[base + 1] = v;
        pixels[base + 2] = v;
        pixels[base + 3] = 255;
    }
    pixels
}
