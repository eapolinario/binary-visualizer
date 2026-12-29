//! Pure-Rust, `wasm32`-compatible core byte-analysis algorithms for
//! binary visualization: 2D byte-pair heatmaps, 3D byte-triplet point clouds,
//! and positional byte-frequency minimaps.

mod minimap;
mod pairs;
mod scale;
mod triplets;

pub use minimap::{
    analyze_minimap, render_minimap_brightness, MinimapAccumulator, MinimapAnalysis,
    DEFAULT_MINIMAP_BINS,
};
pub use pairs::{analyze_pairs, render_pairs_rgba, PairAccumulator, PairAnalysis};
pub use scale::{brightness, ParseScaleError, Scale};
pub use triplets::{
    analyze_triplet_stats, analyze_triplets, pack_triplets_f32, TripletAccumulator,
    TripletAnalysis, TripletStats, DEFAULT_TRIPLET_DENSE_THRESHOLD,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    // -------------------------------------------------------------------------
    // Scale & brightness tests
    // -------------------------------------------------------------------------

    #[test]
    fn scale_conversions() {
        assert_eq!(Scale::try_from(0), Ok(Scale::Log));
        assert_eq!(Scale::try_from(1), Ok(Scale::Sqrt));
        assert_eq!(Scale::try_from(2), Ok(Scale::Linear));
        assert!(Scale::try_from(3).is_err());
        assert!(Scale::try_from(255).is_err());

        assert_eq!(u8::from(Scale::Log), 0);
        assert_eq!(u8::from(Scale::Sqrt), 1);
        assert_eq!(u8::from(Scale::Linear), 2);

        assert_eq!(Scale::from_str("log"), Ok(Scale::Log));
        assert_eq!(Scale::from_str("LOG"), Ok(Scale::Log));
        assert_eq!(Scale::from_str("sqrt"), Ok(Scale::Sqrt));
        assert_eq!(Scale::from_str("Sqrt"), Ok(Scale::Sqrt));
        assert_eq!(Scale::from_str("linear"), Ok(Scale::Linear));
        assert!(Scale::from_str("invalid").is_err());

        assert_eq!(Scale::Log.to_string(), "log");
        assert_eq!(Scale::Sqrt.to_string(), "sqrt");
        assert_eq!(Scale::Linear.to_string(), "linear");
    }

    #[test]
    fn brightness_curves_and_clamping() {
        // Zero value or zero max always maps to 0
        for scale in [Scale::Log, Scale::Sqrt, Scale::Linear] {
            assert_eq!(brightness(0, 100, scale), 0);
            assert_eq!(brightness(0, 0, scale), 0);
            assert_eq!(brightness(10, 0, scale), 0);
            assert_eq!(brightness(100, 100, scale), 255);
            // Values above max clamp to 255
            assert_eq!(brightness(200, 100, scale), 255);
        }

        // Exact reference points matching wasm/src/lib.rs & visualize.py
        assert_eq!(brightness(50, 100, Scale::Linear), 128);
        assert_eq!(brightness(25, 100, Scale::Sqrt), 128);

        // Log curve highlights rare values more than sqrt, which highlights more than linear
        let b_log = brightness(1, 10_000, Scale::Log);
        let b_sqrt = brightness(1, 10_000, Scale::Sqrt);
        let b_lin = brightness(1, 10_000, Scale::Linear);
        assert!(b_log > b_sqrt);
        assert!(b_sqrt > b_lin);

        // Faintest non-zero value is clamped up to 1 (never pure black)
        assert_eq!(brightness(1, 10_000, Scale::Linear), 1);
        assert_eq!(brightness(1, u64::MAX, Scale::Linear), 1);
        assert_eq!(brightness(1, u64::MAX, Scale::Sqrt), 1);
        // Log compresses 2^64 to ~64*ln(2), so ln(2)/ln(2^64) * 255 ≈ 3.98 -> 4
        assert_eq!(brightness(1, u64::MAX, Scale::Log), 4);
    }

    // -------------------------------------------------------------------------
    // 2D pair analysis tests
    // -------------------------------------------------------------------------

    #[test]
    fn pairs_empty_and_single_byte() {
        let empty = analyze_pairs(&[]);
        assert_eq!(empty.grid.len(), 65536);
        assert_eq!(empty.file_size, 0);
        assert_eq!(empty.unique_pairs, 0);
        assert_eq!(empty.max_count, 0);
        let rgba = render_pairs_rgba(&empty, Scale::Log);
        assert_eq!(rgba.len(), 256 * 256 * 4);
        for i in 0..65536 {
            assert_eq!(&rgba[i * 4..i * 4 + 4], &[0, 0, 0, 255]);
        }

        let single = analyze_pairs(&[0x42]);
        assert_eq!(single.file_size, 1);
        assert_eq!(single.unique_pairs, 0);
        assert_eq!(single.max_count, 0);
    }

    #[test]
    fn pairs_two_bytes_and_gradient() {
        let two = analyze_pairs(&[0x41, 0x42]);
        assert_eq!(two.file_size, 2);
        assert_eq!(two.unique_pairs, 1);
        assert_eq!(two.max_count, 1);
        assert_eq!(two.grid[0x42 * 256 + 0x41], 1);
        let rgba = render_pairs_rgba(&two, Scale::Log);
        let base = (0x42 * 256 + 0x41) * 4;
        assert_eq!(&rgba[base..base + 4], &[255, 255, 255, 255]);

        // [0, 1, 0, 1, 0, 2] -> (0,1) x2, (1,0) x2, (0,2) x1
        let data = [0u8, 1, 0, 1, 0, 2];
        let analysis = analyze_pairs(&data);
        assert_eq!(analysis.file_size, 6);
        assert_eq!(analysis.unique_pairs, 3);
        assert_eq!(analysis.max_count, 2);
        let rgba = render_pairs_rgba(&analysis, Scale::Linear);
        assert_eq!(rgba[256 * 4], 255);
        assert_eq!(rgba[(2 * 256) * 4], 128);
    }

    #[test]
    fn pairs_chunk_boundaries_match_whole_slice() {
        let data: Vec<u8> = (0..500).map(|i| ((i * 73 + 19) % 256) as u8).collect();
        let expected = analyze_pairs(&data);

        for chunk_size in [1usize, 2, 3, 7, 64, 500] {
            let mut acc = PairAccumulator::new();
            acc.push(&[]); // empty chunk before
            for chunk in data.chunks(chunk_size) {
                acc.push(chunk);
                acc.push(&[]); // empty chunk between
            }
            let actual = acc.finish();
            assert_eq!(actual, expected, "mismatch for chunk_size={chunk_size}");
        }
    }

    // -------------------------------------------------------------------------
    // 3D triplet analysis tests
    // -------------------------------------------------------------------------

    #[test]
    fn triplets_empty_one_two_and_three_bytes() {
        for input in [&[][..], &[0x10][..], &[0x10, 0x20][..]] {
            let analysis = analyze_triplets(input, 0);
            assert_eq!(analysis.file_size, input.len() as u64);
            assert_eq!(analysis.unique_triplets, 0);
            assert_eq!(analysis.max_count, 0);
            assert!(analysis.entries.is_empty());
            assert!(pack_triplets_f32(&analysis, Scale::Log).is_empty());
        }

        let single = analyze_triplets(&[0x10, 0x20, 0x30], 0);
        assert_eq!(single.file_size, 3);
        assert_eq!(single.unique_triplets, 1);
        assert_eq!(single.max_count, 1);
        assert_eq!(single.entries, vec![([0x10, 0x20, 0x30], 1)]);
        let packed = pack_triplets_f32(&single, Scale::Log);
        assert_eq!(packed, vec![16.0, 32.0, 48.0, 1.0]);
    }

    #[test]
    fn triplets_deterministic_tie_breaking_and_max_points() {
        // [0, 1, 2, 3, 4] -> (0,1,2):1, (1,2,3):1, (2,3,4):1
        let analysis = analyze_triplets(&[0, 1, 2, 3, 4], 2);
        assert_eq!(analysis.file_size, 5);
        assert_eq!(analysis.unique_triplets, 3);
        assert_eq!(analysis.max_count, 1);
        assert_eq!(analysis.entries, vec![([0, 1, 2], 1), ([1, 2, 3], 1)]);
    }

    #[test]
    fn triplets_chunk_boundaries_match_whole_slice() {
        let data: Vec<u8> = (0..600).map(|i| ((i * 53 + 11) % 32) as u8).collect();
        let expected_all = analyze_triplets(&data, 0);
        let expected_top = analyze_triplets(&data, 25);

        for chunk_size in [1usize, 2, 3, 4, 7, 17, 600] {
            let mut acc_all = TripletAccumulator::new();
            let mut acc_top = TripletAccumulator::new();
            acc_all.push(&[]);
            acc_top.push(&[]);
            for chunk in data.chunks(chunk_size) {
                acc_all.push(chunk);
                acc_all.push(&[]);
                acc_top.push(chunk);
                acc_top.push(&[]);
            }
            assert_eq!(
                acc_all.finish(0),
                expected_all,
                "all mismatch for chunk_size={chunk_size}"
            );
            assert_eq!(
                acc_top.finish(25),
                expected_top,
                "top mismatch for chunk_size={chunk_size}"
            );
        }
    }

    #[test]
    fn triplets_sparse_to_dense_equivalence() {
        // Generate deterministic data with many distinct triplets and varied counts
        let mut data = Vec::with_capacity(4000);
        for i in 0u32..2000 {
            data.push(((i * 37 + 5) % 64) as u8);
            data.push(((i * 91 + 17) % 64) as u8);
        }
        // Repeat a pattern to create high-frequency winners alongside ties
        for _ in 0..10 {
            data.extend_from_slice(&[0xAA, 0xBB, 0xCC]);
        }

        // Sparse-only reference (threshold larger than possible unique triplets)
        let mut sparse_all = TripletAccumulator::with_dense_threshold(usize::MAX);
        sparse_all.push(&data);
        assert!(!sparse_all.is_dense());
        let expected_all = sparse_all.finish(0);

        let mut sparse_top = TripletAccumulator::with_dense_threshold(usize::MAX);
        sparse_top.push(&data);
        let expected_top = sparse_top.finish(50);

        // Dense-promoted accumulator (promotes mid-stream at threshold = 32)
        let mut dense_all = TripletAccumulator::with_dense_threshold(32);
        for chunk in data.chunks(19) {
            dense_all.push(chunk);
        }
        assert!(dense_all.is_dense());
        let actual_all = dense_all.finish(0);
        assert_eq!(actual_all, expected_all);

        let mut dense_top = TripletAccumulator::with_dense_threshold(32);
        for chunk in data.chunks(19) {
            dense_top.push(chunk);
        }
        assert!(dense_top.is_dense());
        let actual_top = dense_top.finish(50);
        assert_eq!(actual_top, expected_top);
    }

    // -------------------------------------------------------------------------
    // Minimap analysis tests
    // -------------------------------------------------------------------------

    #[test]
    fn minimap_validation_and_empty() {
        assert!(analyze_minimap(&[1, 2, 3], 0).is_err());
        assert!(MinimapAccumulator::new(10, 0).is_err());

        let empty = analyze_minimap(&[], DEFAULT_MINIMAP_BINS).unwrap();
        assert_eq!(empty.file_size, 0);
        assert_eq!(empty.num_bins, DEFAULT_MINIMAP_BINS);
        assert_eq!(empty.freq, [0u64; 256]);
        assert_eq!(empty.bins.len(), 256);
        assert!(empty.bins.iter().all(|b| b.is_empty()));
        assert_eq!(render_minimap_brightness(&empty, Scale::Log), [0u8; 256]);

        let mut acc = MinimapAccumulator::new(0, DEFAULT_MINIMAP_BINS).unwrap();
        acc.push(&[]);
        assert_eq!(acc.finish(), empty);
    }

    #[test]
    fn minimap_matches_exact_integer_offset_formula() {
        let data: Vec<u8> = (0..137).map(|i| ((i * 37 + 13) % 256) as u8).collect();
        let file_size = data.len() as u64;

        for num_bins in [1usize, 6, 7, 16, 137, 1024] {
            let mut expected_freq = [0u64; 256];
            let mut expected_bins = vec![Vec::new(); 256];

            for (offset, &b) in data.iter().enumerate() {
                let bi = b as usize;
                expected_freq[bi] += 1;
                let idx = ((offset as u128 * num_bins as u128) / file_size as u128) as usize;
                if expected_bins[bi].is_empty() {
                    expected_bins[bi] = vec![0u64; num_bins];
                }
                expected_bins[bi][idx] += 1;
            }

            let analysis = analyze_minimap(&data, num_bins).unwrap();
            assert_eq!(analysis.file_size, file_size);
            assert_eq!(analysis.num_bins, num_bins);
            assert_eq!(analysis.freq, expected_freq);
            assert_eq!(analysis.bins, expected_bins);

            // Streaming MinimapAccumulator must match identically for any chunking
            for chunk_size in [1usize, 3, 17, 100, 137] {
                let mut acc = MinimapAccumulator::new(file_size, num_bins).unwrap();
                for chunk in data.chunks(chunk_size) {
                    acc.push(chunk);
                }
                let streamed = acc.finish();
                assert_eq!(
                    streamed, analysis,
                    "streaming mismatch for num_bins={num_bins}, chunk_size={chunk_size}"
                );
            }
        }
    }

    #[test]
    fn minimap_brightness_matches_scale() {
        let data = [0u8, 0, 0, 0, 1, 1, 2];
        let analysis = analyze_minimap(&data, 4).unwrap();
        let bright = render_minimap_brightness(&analysis, Scale::Linear);
        assert_eq!(bright[0], 255); // count 4 / 4
        assert_eq!(bright[1], 128); // count 2 / 4
        assert_eq!(bright[2], 64); // count 1 / 4
        assert_eq!(bright[3], 0); // absent byte
    }

    #[test]
    fn triplets_dense_large_max_points_and_stats_only() {
        let data: Vec<u8> = (0..100u8).collect();
        let mut dense_huge = TripletAccumulator::with_dense_threshold(10);
        dense_huge.push(&data);
        assert!(dense_huge.is_dense());
        let res = dense_huge.finish(usize::MAX);
        assert_eq!(res.unique_triplets, 98);
        assert_eq!(res.entries.len(), 98);
        assert_eq!(res.max_count, 1);

        let mut dense_large_heap = TripletAccumulator::with_dense_threshold(10);
        dense_large_heap.push(&data);
        let res2 = dense_large_heap.finish(10_000_000);
        assert_eq!(res2.entries.len(), 98);

        let stats_sparse = analyze_triplet_stats(&data);
        assert_eq!(stats_sparse.file_size, 100);
        assert_eq!(stats_sparse.unique_triplets, 98);
        assert_eq!(stats_sparse.max_count, 1);

        let mut dense_stats_acc = TripletAccumulator::with_dense_threshold(10);
        dense_stats_acc.push(&data);
        assert!(dense_stats_acc.is_dense());
        assert_eq!(dense_stats_acc.finish_stats(), stats_sparse);
    }
}
