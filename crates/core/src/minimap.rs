use crate::scale::{brightness, Scale};

/// Default number of positional bins for minimap analysis.
pub const DEFAULT_MINIMAP_BINS: usize = 1024;

/// Result of single-pass byte-frequency and positional-bin analysis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinimapAnalysis {
    /// Total occurrences of each byte value `0x00..=0xFF`.
    pub freq: [u64; 256],
    /// Positional bin counts per byte value (length 256). Entry `b` is empty
    /// when `freq[b] == 0`, or has length `num_bins` otherwise.
    pub bins: Vec<Vec<u64>>,
    /// Total number of input bytes processed.
    pub file_size: u64,
    /// Number of positional bins requested.
    pub num_bins: usize,
}

#[inline]
fn bin_end(bin_idx: usize, file_size: u64, num_bins: usize) -> u64 {
    let nb = num_bins as u128;
    let fs = file_size as u128;
    ((bin_idx as u128 + 1) * fs).div_ceil(nb) as u64
}

/// Streaming single-pass accumulator for minimap byte-binning analysis when the
/// total `file_size` is known up front.
///
/// Uses exact `u128` ceiling bin boundaries equivalent to
/// `bin_idx = offset * num_bins / file_size`, keeping memory bounded at
/// `O(256 * num_bins)` regardless of file size.
#[derive(Debug, Clone)]
pub struct MinimapAccumulator {
    file_size: u64,
    num_bins: usize,
    offset: u64,
    current_bin: usize,
    current_bin_end: u64,
    freq: [u64; 256],
    bins: Vec<Vec<u64>>,
}

impl MinimapAccumulator {
    /// Create a streaming minimap accumulator for a stream of `file_size` bytes
    /// partitioned into `num_bins` positional buckets.
    pub fn new(file_size: u64, num_bins: usize) -> Result<Self, &'static str> {
        if num_bins < 1 {
            return Err("num_bins must be >= 1");
        }
        let current_bin_end = if file_size == 0 {
            0
        } else {
            bin_end(0, file_size, num_bins)
        };
        Ok(Self {
            file_size,
            num_bins,
            offset: 0,
            current_bin: 0,
            current_bin_end,
            freq: [0u64; 256],
            bins: vec![Vec::new(); 256],
        })
    }

    /// Feed the next chunk of bytes into the accumulator.
    pub fn push(&mut self, chunk: &[u8]) {
        if chunk.is_empty() {
            return;
        }

        let mut pos = 0usize;
        while pos < chunk.len() && self.offset < self.file_size {
            while self.current_bin_end <= self.offset && self.current_bin + 1 < self.num_bins {
                self.current_bin += 1;
                self.current_bin_end = bin_end(self.current_bin, self.file_size, self.num_bins);
            }

            let remaining_in_bin = self.current_bin_end - self.offset;
            let remaining_in_chunk = (chunk.len() - pos) as u64;
            let take = remaining_in_bin.min(remaining_in_chunk) as usize;
            let slice = &chunk[pos..pos + take];
            let bin_idx = self.current_bin;

            self.accumulate_slice(slice, bin_idx);

            self.offset += take as u64;
            pos += take;
        }

        // Safely absorb any trailing bytes if the stream grew beyond its
        // initial reported file_size.
        if pos < chunk.len() {
            let last_bin = self.num_bins - 1;
            self.accumulate_slice(&chunk[pos..], last_bin);
            self.offset += (chunk.len() - pos) as u64;
        }
    }

    fn accumulate_slice(&mut self, slice: &[u8], bin_idx: usize) {
        if slice.len() < 64 {
            for &b in slice {
                let bi = b as usize;
                self.freq[bi] += 1;
                if self.bins[bi].is_empty() {
                    self.bins[bi] = vec![0u64; self.num_bins];
                }
                self.bins[bi][bin_idx] += 1;
            }
        } else {
            let mut local = [0u64; 256];
            for &b in slice {
                local[b as usize] += 1;
            }
            for (bi, &count) in local.iter().enumerate() {
                if count > 0 {
                    self.freq[bi] += count;
                    if self.bins[bi].is_empty() {
                        self.bins[bi] = vec![0u64; self.num_bins];
                    }
                    self.bins[bi][bin_idx] += count;
                }
            }
        }
    }

    /// Finalize the minimap accumulation.
    pub fn finish(self) -> MinimapAnalysis {
        MinimapAnalysis {
            freq: self.freq,
            bins: self.bins,
            file_size: self.offset,
            num_bins: self.num_bins,
        }
    }
}

/// Analyze byte frequencies and positional bins for an in-memory byte slice
/// using exact `u128` integer ceiling bin boundaries:
/// `start = (idx * file_size + num_bins - 1) / num_bins`,
/// `end = ((idx + 1) * file_size + num_bins - 1) / num_bins`.
pub fn analyze_minimap(data: &[u8], num_bins: usize) -> Result<MinimapAnalysis, &'static str> {
    if num_bins < 1 {
        return Err("num_bins must be >= 1");
    }

    let mut freq = [0u64; 256];
    let mut bins = vec![Vec::new(); 256];
    let file_size = data.len() as u64;

    if file_size == 0 {
        return Ok(MinimapAnalysis {
            freq,
            bins,
            file_size: 0,
            num_bins,
        });
    }

    let fs = file_size as u128;
    let nb = num_bins as u128;

    for idx in 0..num_bins {
        let i = idx as u128;
        let start = (i * fs).div_ceil(nb) as usize;
        let end = ((i + 1) * fs).div_ceil(nb) as usize;
        if start >= end {
            continue;
        }
        let mut local = [0u64; 256];
        for &b in &data[start..end] {
            local[b as usize] += 1;
        }
        for (bi, &count) in local.iter().enumerate() {
            if count > 0 {
                freq[bi] += count;
                if bins[bi].is_empty() {
                    bins[bi] = vec![0u64; num_bins];
                }
                bins[bi][idx] = count;
            }
        }
    }

    Ok(MinimapAnalysis {
        freq,
        bins,
        file_size,
        num_bins,
    })
}

/// Compute 0-255 brightness values for each byte row `0x00..=0xFF` in a minimap.
pub fn render_minimap_brightness(analysis: &MinimapAnalysis, scale: Scale) -> [u8; 256] {
    let peak = analysis.freq.iter().copied().max().unwrap_or(0);
    let mut out = [0u8; 256];
    for (slot, &count) in out.iter_mut().zip(analysis.freq.iter()) {
        *slot = brightness(count, peak, scale);
    }
    out
}
