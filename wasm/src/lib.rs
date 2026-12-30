use binary_visualizer_core::{
    analyze_minimap, analyze_pairs, analyze_triplet_stats, analyze_triplets, pack_triplets_f32,
    render_minimap_brightness, render_pairs_rgba, MinimapAccumulator, MinimapAnalysis,
    PairAccumulator, PairAnalysis, Scale, TripletAccumulator, TripletAnalysis,
};
use wasm_bindgen::prelude::*;

fn parse_scale(scale: u8) -> Scale {
    Scale::try_from(scale).unwrap_or(Scale::Linear)
}

/// Single-pass 2D byte-pair visualization result with JS-safe `f64` stats.
#[wasm_bindgen]
pub struct PairResult {
    pixels: Vec<u8>,
    file_size: f64,
    unique_pairs: f64,
    max_count: f64,
}

#[wasm_bindgen]
impl PairResult {
    /// RGBA pixel buffer (`256 * 256 * 4` bytes) ready for an `ImageData`.
    pub fn pixels(&self) -> Vec<u8> {
        self.pixels.clone()
    }

    pub fn file_size(&self) -> f64 {
        self.file_size
    }

    pub fn unique_pairs(&self) -> f64 {
        self.unique_pairs
    }

    pub fn max_count(&self) -> f64 {
        self.max_count
    }
}

/// Analyze consecutive byte pairs and render a 256x256 RGBA image in one pass.
#[wasm_bindgen]
pub fn analyze_pairs_wasm(data: &[u8], scale: u8) -> PairResult {
    let analysis = analyze_pairs(data);
    let pixels = render_pairs_rgba(&analysis, parse_scale(scale));
    PairResult {
        pixels,
        file_size: analysis.file_size as f64,
        unique_pairs: analysis.unique_pairs as f64,
        max_count: analysis.max_count as f64,
    }
}

/// Single-pass 3D byte-triplet visualization result with JS-safe `f64` stats.
#[wasm_bindgen]
pub struct TripletResult {
    points: Vec<f32>,
    file_size: f64,
    unique_triplets: f64,
    max_count: f64,
}

#[wasm_bindgen]
impl TripletResult {
    /// Packed `[x, y, z, brightness_0_to_1, ...]` points for Three.js.
    pub fn points(&self) -> Vec<f32> {
        self.points.clone()
    }

    pub fn file_size(&self) -> f64 {
        self.file_size
    }

    pub fn unique_triplets(&self) -> f64 {
        self.unique_triplets
    }

    pub fn max_count(&self) -> f64 {
        self.max_count
    }
}

/// Analyze consecutive byte triplets and pack point-cloud floats in one pass.
#[wasm_bindgen]
pub fn analyze_triplets_wasm(data: &[u8], scale: u8, max_points: u32) -> TripletResult {
    let analysis = analyze_triplets(data, max_points as usize);
    let points = pack_triplets_f32(&analysis, parse_scale(scale));
    TripletResult {
        points,
        file_size: analysis.file_size as f64,
        unique_triplets: analysis.unique_triplets as f64,
        max_count: analysis.max_count as f64,
    }
}

/// Single-pass byte-frequency and positional-bin minimap result.
#[wasm_bindgen]
pub struct MinimapResult {
    brightness: Vec<u8>,
    freq: Vec<f64>,
    bins: Vec<Vec<u64>>,
    file_size: f64,
    unique_bytes: u32,
    max_count: f64,
    num_bins: u32,
}

#[wasm_bindgen]
impl MinimapResult {
    /// Grayscale brightness values (length 256) for byte rows `0x00..=0xFF`.
    pub fn brightness(&self) -> Vec<u8> {
        self.brightness.clone()
    }

    /// Frequency counts (length 256) for byte values `0x00..=0xFF`.
    pub fn freq(&self) -> Vec<f64> {
        self.freq.clone()
    }

    /// Positional bin counts for `byte_val` (empty if absent, otherwise length `num_bins`).
    pub fn bins_for_byte(&self, byte_val: u8) -> Vec<f64> {
        self.bins[byte_val as usize]
            .iter()
            .map(|&count| count as f64)
            .collect()
    }

    pub fn file_size(&self) -> f64 {
        self.file_size
    }

    pub fn unique_bytes(&self) -> u32 {
        self.unique_bytes
    }

    pub fn max_count(&self) -> f64 {
        self.max_count
    }

    pub fn num_bins(&self) -> u32 {
        self.num_bins
    }
}

/// Analyze byte frequencies and positional bins in one pass.
/// `num_bins` is clamped to at least 1.
#[wasm_bindgen]
pub fn analyze_minimap_wasm(data: &[u8], scale: u8, num_bins: u32) -> MinimapResult {
    let clamped_bins = num_bins.max(1);
    let analysis =
        analyze_minimap(data, clamped_bins as usize).expect("clamped num_bins is always >= 1");
    let brightness = render_minimap_brightness(&analysis, parse_scale(scale)).to_vec();
    let unique_bytes = analysis.freq.iter().filter(|&&c| c > 0).count() as u32;
    let max_count = analysis.freq.iter().copied().max().unwrap_or(0) as f64;
    let freq = analysis.freq.iter().map(|&c| c as f64).collect();

    MinimapResult {
        brightness,
        freq,
        bins: analysis.bins,
        file_size: analysis.file_size as f64,
        unique_bytes,
        max_count,
        num_bins: clamped_bins,
    }
}

// -------------------------------------------------------------------------
// Streaming scanners & cached analyses (used by web/worker.js for chunked,
// non-blocking processing and instant tone-mapping re-renders)
// -------------------------------------------------------------------------

/// Streaming 2D byte-pair accumulator exposed to Web Workers.
#[wasm_bindgen]
pub struct PairScanner {
    acc: PairAccumulator,
}

#[wasm_bindgen]
impl PairScanner {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            acc: PairAccumulator::new(),
        }
    }

    pub fn push(&mut self, chunk: &[u8]) {
        self.acc.push(chunk);
    }

    pub fn finish(self) -> PairAnalysisWasm {
        PairAnalysisWasm {
            analysis: self.acc.finish(),
        }
    }
}

impl Default for PairScanner {
    fn default() -> Self {
        Self::new()
    }
}

/// Cached 2D pair counts allowing instant re-rendering across tone-mapping scales.
#[wasm_bindgen]
pub struct PairAnalysisWasm {
    analysis: PairAnalysis,
}

#[wasm_bindgen]
impl PairAnalysisWasm {
    pub fn render_rgba(&self, scale: u8) -> Vec<u8> {
        render_pairs_rgba(&self.analysis, parse_scale(scale))
    }

    pub fn file_size(&self) -> f64 {
        self.analysis.file_size as f64
    }

    pub fn unique_pairs(&self) -> f64 {
        self.analysis.unique_pairs as f64
    }

    pub fn max_count(&self) -> f64 {
        self.analysis.max_count as f64
    }
}

/// Streaming 3D byte-triplet accumulator exposed to Web Workers.
#[wasm_bindgen]
pub struct TripletScanner {
    acc: TripletAccumulator,
}

#[wasm_bindgen]
impl TripletScanner {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            acc: TripletAccumulator::new(),
        }
    }

    pub fn push(&mut self, chunk: &[u8]) {
        self.acc.push(chunk);
    }

    pub fn finish(self, max_points: u32) -> TripletAnalysisWasm {
        TripletAnalysisWasm {
            analysis: self.acc.finish(max_points as usize),
        }
    }
}

impl Default for TripletScanner {
    fn default() -> Self {
        Self::new()
    }
}

/// Cached 3D triplet top-K entries allowing instant re-rendering across scales.
#[wasm_bindgen]
pub struct TripletAnalysisWasm {
    analysis: TripletAnalysis,
}

#[wasm_bindgen]
impl TripletAnalysisWasm {
    pub fn pack_points(&self, scale: u8) -> Vec<f32> {
        pack_triplets_f32(&self.analysis, parse_scale(scale))
    }

    pub fn file_size(&self) -> f64 {
        self.analysis.file_size as f64
    }

    pub fn unique_triplets(&self) -> f64 {
        self.analysis.unique_triplets as f64
    }

    pub fn max_count(&self) -> f64 {
        self.analysis.max_count as f64
    }
}

/// Streaming byte-frequency and positional-bin accumulator exposed to Web Workers.
#[wasm_bindgen]
pub struct MinimapScanner {
    acc: MinimapAccumulator,
    num_bins: u32,
}

#[wasm_bindgen]
impl MinimapScanner {
    #[wasm_bindgen(constructor)]
    pub fn new(file_size: f64, num_bins: u32) -> Self {
        let clamped_bins = num_bins.max(1);
        let size = if file_size.is_finite() && file_size > 0.0 {
            file_size as u64
        } else {
            0
        };
        let acc = MinimapAccumulator::new(size, clamped_bins as usize)
            .expect("clamped num_bins is always >= 1");
        Self {
            acc,
            num_bins: clamped_bins,
        }
    }

    pub fn push(&mut self, chunk: &[u8]) {
        self.acc.push(chunk);
    }

    pub fn finish(self) -> MinimapAnalysisWasm {
        let analysis = self.acc.finish();
        let unique_bytes = analysis.freq.iter().filter(|&&c| c > 0).count() as u32;
        let max_count = analysis.freq.iter().copied().max().unwrap_or(0) as f64;
        MinimapAnalysisWasm {
            analysis,
            unique_bytes,
            max_count,
            num_bins: self.num_bins,
        }
    }
}

/// Cached minimap bin data allowing instant re-rendering across scales.
#[wasm_bindgen]
pub struct MinimapAnalysisWasm {
    analysis: MinimapAnalysis,
    unique_bytes: u32,
    max_count: f64,
    num_bins: u32,
}

#[wasm_bindgen]
impl MinimapAnalysisWasm {
    pub fn brightness(&self, scale: u8) -> Vec<u8> {
        render_minimap_brightness(&self.analysis, parse_scale(scale)).to_vec()
    }

    pub fn freq(&self) -> Vec<f64> {
        self.analysis.freq.iter().map(|&c| c as f64).collect()
    }

    pub fn bins_for_byte(&self, byte_val: u8) -> Vec<f64> {
        self.analysis.bins[byte_val as usize]
            .iter()
            .map(|&count| count as f64)
            .collect()
    }

    pub fn file_size(&self) -> f64 {
        self.analysis.file_size as f64
    }

    pub fn unique_bytes(&self) -> u32 {
        self.unique_bytes
    }

    pub fn max_count(&self) -> f64 {
        self.max_count
    }

    pub fn num_bins(&self) -> u32 {
        self.num_bins
    }
}

// -------------------------------------------------------------------------
// Legacy exports (delegating to binary_visualizer_core for compatibility)
// -------------------------------------------------------------------------

/// Accepts raw file bytes and a scale mode (0=log, 1=sqrt, 2=linear).
/// Returns RGBA pixel data (256 * 256 * 4 bytes) ready for an ImageData.
#[wasm_bindgen]
pub fn visualize(data: &[u8], scale: u8) -> Vec<u8> {
    let analysis = analyze_pairs(data);
    render_pairs_rgba(&analysis, parse_scale(scale))
}

/// Return basic stats about the file: [file_size, unique_pairs, max_count].
#[wasm_bindgen]
pub fn file_stats(data: &[u8]) -> Vec<u32> {
    let analysis = analyze_pairs(data);
    vec![
        analysis.file_size.min(u32::MAX as u64) as u32,
        analysis.unique_pairs.min(u32::MAX as u64) as u32,
        analysis.max_count.min(u32::MAX as u64) as u32,
    ]
}

/// Scan byte triplets and return packed [x, y, z, brightness, ...] as f32.
/// Keeps at most `max_points` triplets (highest frequency first).
#[wasm_bindgen]
pub fn triplet_data(data: &[u8], scale: u8, max_points: u32) -> Vec<f32> {
    let analysis = analyze_triplets(data, max_points as usize);
    pack_triplets_f32(&analysis, parse_scale(scale))
}

/// Return stats for triplet mode: [file_size, unique_triplets, max_count].
#[wasm_bindgen]
pub fn triplet_stats(data: &[u8]) -> Vec<u32> {
    let stats = analyze_triplet_stats(data);
    vec![
        stats.file_size.min(u32::MAX as u64) as u32,
        stats.unique_triplets.min(u32::MAX as u64) as u32,
        stats.max_count.min(u32::MAX as u64) as u32,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyze_pairs_wasm_empty_and_single_byte() {
        let empty = analyze_pairs_wasm(&[], 0);
        assert_eq!(empty.file_size(), 0.0);
        assert_eq!(empty.unique_pairs(), 0.0);
        assert_eq!(empty.max_count(), 0.0);
        let pixels = empty.pixels();
        assert_eq!(pixels.len(), 256 * 256 * 4);
        for i in 0..256 * 256 {
            assert_eq!(&pixels[i * 4..i * 4 + 4], &[0, 0, 0, 255]);
        }

        let single = analyze_pairs_wasm(&[0x42], 0);
        assert_eq!(single.file_size(), 1.0);
        assert_eq!(single.unique_pairs(), 0.0);
        assert_eq!(single.max_count(), 0.0);
        let single_pixels = single.pixels();
        assert_eq!(single_pixels.len(), 256 * 256 * 4);
        for i in 0..256 * 256 {
            assert_eq!(&single_pixels[i * 4..i * 4 + 4], &[0, 0, 0, 255]);
        }
    }

    #[test]
    fn analyze_pairs_wasm_gradient_and_scales() {
        // [0, 1, 0, 1, 0, 2] -> (0,1) x2, (1,0) x2, (0,2) x1
        let data = [0u8, 1, 0, 1, 0, 2];

        let lin = analyze_pairs_wasm(&data, 2);
        assert_eq!(lin.file_size(), 6.0);
        assert_eq!(lin.unique_pairs(), 3.0);
        assert_eq!(lin.max_count(), 2.0);
        let lin_px = lin.pixels();
        assert_eq!(lin_px[256 * 4], 255); // (0, 1) count 2 -> 255
        assert_eq!(lin_px[(2 * 256) * 4], 128); // (0, 2) count 1 -> 128

        let sqrt_res = analyze_pairs_wasm(&data, 1);
        let log_res = analyze_pairs_wasm(&data, 0);
        let fallback_res = analyze_pairs_wasm(&data, 99);

        let b_lin = lin_px[(2 * 256) * 4];
        let b_sqrt = sqrt_res.pixels()[(2 * 256) * 4];
        let b_log = log_res.pixels()[(2 * 256) * 4];
        assert!(b_sqrt > b_lin);
        assert!(b_log > b_lin);
        assert_eq!(fallback_res.pixels(), lin_px);
    }

    #[test]
    fn analyze_triplets_wasm_empty_single_and_truncation() {
        for input in [&[][..], &[1][..], &[1, 2][..]] {
            let res = analyze_triplets_wasm(input, 0, 0);
            assert_eq!(res.file_size(), input.len() as f64);
            assert_eq!(res.unique_triplets(), 0.0);
            assert_eq!(res.max_count(), 0.0);
            assert!(res.points().is_empty());
        }

        let single = analyze_triplets_wasm(&[0x10, 0x20, 0x30], 0, 0);
        assert_eq!(single.file_size(), 3.0);
        assert_eq!(single.unique_triplets(), 1.0);
        assert_eq!(single.max_count(), 1.0);
        assert_eq!(single.points(), vec![16.0, 32.0, 48.0, 1.0]);

        // 6 bytes -> (0,1,2) x2, (1,2,0) x1, (2,0,1) x1 -> 3 unique, max 2
        let truncated = analyze_triplets_wasm(&[0, 1, 2, 0, 1, 2], 2, 2);
        assert_eq!(truncated.file_size(), 6.0);
        assert_eq!(truncated.unique_triplets(), 3.0);
        assert_eq!(truncated.max_count(), 2.0);
        let pts = truncated.points();
        assert_eq!(pts.len(), 8); // 2 triplets * 4 floats
        assert_eq!(&pts[0..4], &[0.0, 1.0, 2.0, 1.0]);
        assert!((pts[7] - (128.0 / 255.0)).abs() < 1e-6);
    }

    #[test]
    fn analyze_minimap_wasm_empty_and_single_byte() {
        let empty = analyze_minimap_wasm(&[], 0, 16);
        assert_eq!(empty.file_size(), 0.0);
        assert_eq!(empty.unique_bytes(), 0);
        assert_eq!(empty.max_count(), 0.0);
        assert_eq!(empty.num_bins(), 16);
        assert_eq!(empty.brightness(), vec![0u8; 256]);
        assert_eq!(empty.freq(), vec![0.0; 256]);
        assert!(empty.bins_for_byte(0).is_empty());

        let single = analyze_minimap_wasm(&[0x7F], 2, 4);
        assert_eq!(single.file_size(), 1.0);
        assert_eq!(single.unique_bytes(), 1);
        assert_eq!(single.max_count(), 1.0);
        assert_eq!(single.num_bins(), 4);
        assert_eq!(single.brightness()[0x7F], 255);
        assert_eq!(single.brightness()[0x00], 0);
        assert_eq!(single.freq()[0x7F], 1.0);
        assert_eq!(single.bins_for_byte(0x7F), vec![1.0, 0.0, 0.0, 0.0]);
        assert!(single.bins_for_byte(0x00).is_empty());
    }

    #[test]
    fn analyze_minimap_wasm_multi_bin_clamping_and_scales() {
        let data = [0u8, 0, 0, 0, 1, 1, 2, 2];

        // num_bins == 0 must safely clamp to 1
        let clamped = analyze_minimap_wasm(&data, 2, 0);
        assert_eq!(clamped.num_bins(), 1);
        assert_eq!(clamped.bins_for_byte(0), vec![4.0]);
        assert_eq!(clamped.bins_for_byte(1), vec![2.0]);
        assert_eq!(clamped.bins_for_byte(2), vec![2.0]);
        assert!(clamped.bins_for_byte(3).is_empty());

        // 4 bins across 8 bytes -> 2 bytes per bin
        let lin = analyze_minimap_wasm(&data, 2, 4);
        assert_eq!(lin.file_size(), 8.0);
        assert_eq!(lin.unique_bytes(), 3);
        assert_eq!(lin.max_count(), 4.0);
        assert_eq!(lin.num_bins(), 4);
        assert_eq!(lin.bins_for_byte(0), vec![2.0, 2.0, 0.0, 0.0]);
        assert_eq!(lin.bins_for_byte(1), vec![0.0, 0.0, 2.0, 0.0]);
        assert_eq!(lin.bins_for_byte(2), vec![0.0, 0.0, 0.0, 2.0]);
        assert_eq!(lin.brightness()[0], 255);
        assert_eq!(lin.brightness()[1], 128);
        assert_eq!(lin.brightness()[3], 0);

        let sqrt_res = analyze_minimap_wasm(&data, 1, 4);
        let log_res = analyze_minimap_wasm(&data, 0, 4);
        assert!(sqrt_res.brightness()[1] > lin.brightness()[1]);
        assert!(log_res.brightness()[1] > lin.brightness()[1]);
    }

    #[test]
    fn legacy_exports_match_single_pass_results() {
        let data = [0u8, 1, 2, 0, 1, 2, 0, 1, 3];

        let pair_res = analyze_pairs_wasm(&data, 0);
        assert_eq!(visualize(&data, 0), pair_res.pixels());
        assert_eq!(
            file_stats(&data),
            vec![
                pair_res.file_size() as u32,
                pair_res.unique_pairs() as u32,
                pair_res.max_count() as u32,
            ]
        );

        let trip_res = analyze_triplets_wasm(&data, 1, 3);
        assert_eq!(triplet_data(&data, 1, 3), trip_res.points());
        assert_eq!(
            triplet_stats(&data),
            vec![
                trip_res.file_size() as u32,
                trip_res.unique_triplets() as u32,
                trip_res.max_count() as u32,
            ]
        );
    }

    #[test]
    fn streaming_scanners_match_single_pass_across_scales() {
        let data: Vec<u8> = (0..257).map(|i| ((i * 37 + 11) % 256) as u8).collect();

        // 2D streaming across odd chunk boundaries
        let mut pair_scanner = PairScanner::new();
        for chunk in data.chunks(13) {
            pair_scanner.push(chunk);
        }
        let pair_analysis = pair_scanner.finish();
        for scale in [0u8, 1, 2] {
            let expected = analyze_pairs_wasm(&data, scale);
            assert_eq!(pair_analysis.file_size(), expected.file_size());
            assert_eq!(pair_analysis.unique_pairs(), expected.unique_pairs());
            assert_eq!(pair_analysis.max_count(), expected.max_count());
            assert_eq!(pair_analysis.render_rgba(scale), expected.pixels());
        }

        // 3D streaming across odd chunk boundaries
        let mut trip_scanner = TripletScanner::new();
        for chunk in data.chunks(7) {
            trip_scanner.push(chunk);
        }
        let trip_analysis = trip_scanner.finish(50);
        for scale in [0u8, 1, 2] {
            let expected = analyze_triplets_wasm(&data, scale, 50);
            assert_eq!(trip_analysis.file_size(), expected.file_size());
            assert_eq!(trip_analysis.unique_triplets(), expected.unique_triplets());
            assert_eq!(trip_analysis.max_count(), expected.max_count());
            assert_eq!(trip_analysis.pack_points(scale), expected.points());
        }

        // Minimap streaming across odd chunk boundaries
        let mut mm_scanner = MinimapScanner::new(data.len() as f64, 32);
        for chunk in data.chunks(19) {
            mm_scanner.push(chunk);
        }
        let mm_analysis = mm_scanner.finish();
        for scale in [0u8, 1, 2] {
            let expected = analyze_minimap_wasm(&data, scale, 32);
            assert_eq!(mm_analysis.file_size(), expected.file_size());
            assert_eq!(mm_analysis.unique_bytes(), expected.unique_bytes());
            assert_eq!(mm_analysis.max_count(), expected.max_count());
            assert_eq!(mm_analysis.num_bins(), expected.num_bins());
            assert_eq!(mm_analysis.brightness(scale), expected.brightness());
            assert_eq!(mm_analysis.freq(), expected.freq());
            for b in [0u8, 11, 48, 255] {
                assert_eq!(mm_analysis.bins_for_byte(b), expected.bins_for_byte(b));
            }
        }
    }
}
