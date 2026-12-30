# Binary Visualizer

A Rust + WebAssembly tool for visualizing the internal structure of any binary file, inspired by [Christopher Domas's Cantor.Dust dynamic binary visualization work](https://www.youtube.com/watch?v=4bM3Gut1hIk).

A single pure-Rust core (`crates/core`) powers both a fast native CLI (`binary-visualizer`) and a client-side browser app (`wasm/` + `web/`) across three visualization modes:

- **2D Byte Pairs (`2d`):** 256×256 grayscale heatmap (PPM in CLI, Canvas in browser) where pixel `(x, y)` encodes how often byte `x` is followed by byte `y`.
- **3D Byte Triplets (`3d`):** Interactive Three.js WebGL point cloud where `(x, y, z)` encodes consecutive 3-byte sequences colored on a Viridis scale.
- **Byte Minimap (`minimap`):** 256-row byte-frequency strip (`0x00`–`0xFF`) with an interactive, keyboard-accessible binned offset bar showing where any selected byte occurs across the file.

All modes support `log` (default, boosts rare patterns), `sqrt` (softer contrast), and `linear` (raw counts) tone mapping.

## Try It Online

- **[Interactive Web Visualizer](https://eapolinario.github.io/binary-visualizer/visualize.html)** — drag and drop any file locally in your browser (2D, 3D, and Byte Minimap, powered by WebAssembly; files never leave your machine).
- **[Landing Page & Pre-built Gallery](https://eapolinario.github.io/binary-visualizer/)** — browse 230+ pre-generated visualizations across 20+ architectures (x86/x86-64, ARM/AArch64, MIPS, PowerPC, SPARC, Alpha, s390, SuperH, PA-RISC, IA-64, and more) plus video collections.
- **[Technique Guide](https://eapolinario.github.io/binary-visualizer/technique.html)** — visual walkthrough of how sliding byte pairs and triplets map binary structure into 2D/3D space.
- **[`RECTANGLE_ANALYSIS.md`](RECTANGLE_ANALYSIS.md)** — empirical investigation of `[60–75]` byte clusters (x86-64 REX prefixes vs. strings and ELF metadata) in ELF binaries.

## Quickstart

### Requirements

- **Nix with flakes** (recommended — provides the full Rust + `wasm32` + `wasm-pack` + `just` + `miniserve` + `ffmpeg` environment), **or**
- A **Rust toolchain** (with the `wasm32-unknown-unknown` target and `wasm-pack` if building the browser bundle), plus `ffmpeg` for video generation.

### Using Nix

```bash
nix develop        # enter dev shell (or: direnv allow)
nix build          # build ./result/bin/binary-visualizer
nix flake check    # verify package and devShell derivations
```

### Running the CLI

Build or run via `cargo` or `just`:

```bash
# Single-file visualizations
cargo run --release -p binary-visualizer-cli -- --mode 2d -o output.ppm /path/to/binary
cargo run --release -p binary-visualizer-cli -- --mode 3d -o output.html /path/to/binary
cargo run --release -p binary-visualizer-cli -- --mode minimap -o minimap.html /path/to/binary

# Or with Just recipes
just run --mode 2d -o output.ppm /path/to/binary
just run-3d /path/to/binary . log
just run-minimap /path/to/binary . log
```

## CLI Reference

```text
Usage: binary-visualizer [OPTIONS] <INPUT>
       binary-visualizer --batch-dir <DIR> [OPTIONS]
       binary-visualizer ppm-labels --ppm-dir <DIR> --framerate <FPS> --output <FILE> [--pad <N>]

Options:
  -o, --output <PATH>      Output file path (default: output.ppm; .html suffix for 3d/minimap)
      --mode <MODE>        Visualization mode: 2d, 3d, or minimap [default: 2d]
      --scale <SCALE>      Tone-mapping curve: log, sqrt, or linear [default: log]
      --max-points <N>     Maximum triplets to render in 3d mode (0 = unlimited) [default: 100000]
      --bins <N>           Number of positional bins in minimap mode [default: 1024]
      --batch-dir <DIR>    Process all regular files in <DIR> in parallel
      --output-dir <DIR>   Output directory for --batch-dir (default: .)
      --jobs <N>           Parallel worker threads for --batch-dir (0 = auto) [default: 0]
  -h, --help               Print help
  -V, --version            Print version
```

### Visualization Modes

- **2D (`--mode 2d`):** Streams the input in 256 KiB chunks into a fixed 65,536-entry grid (`u64` counts) and writes a 256×256 ASCII P3 PPM image compatible with `ffmpeg`.
- **3D (`--mode 3d`):** Uses an adaptive triplet accumulator (sparse `HashMap<u32, u64>` auto-promoting to a bounded 16.7M-entry dense table for high-entropy inputs with on-demand top-K extraction) and emits a compact standalone Three.js HTML point cloud (Base64-packed 4 bytes/triplet) with orbit controls, axes, and Viridis coloring.
- **Minimap (`--mode minimap`):** Computes exact integer-binned offset distributions (`256 × --bins`) in a single streaming pass and writes a self-contained HTML5 Canvas page with a 256-row strip, labeled byte selector, keyboard navigation (Arrow/Page/Home/End keys), and positional location bar.

## Batch Processing & Video Generation

Process an entire directory of binaries in parallel within a single process:

```bash
# Direct CLI
binary-visualizer --batch-dir /usr/bin --output-dir /tmp/ppm_frames --mode 2d --scale log --jobs 4

# Just recipe (bin_dir out_dir [scale=log] [jobs=0] [mode=2d])
just bin-ppm /usr/bin /tmp/ppm_frames log 4
```

Stitch a directory of `.ppm` frames into a labeled lossless MP4 video (uses `binary-visualizer ppm-labels` to generate the `.ssa` subtitle track and requires `ffmpeg`):

```bash
just ppm-video /tmp/ppm_frames /tmp/output.mp4 4
```

Or run batch 2D PPM generation and video encoding together:

```bash
just bin-video /usr/bin /tmp/ppm_frames /tmp/binaries.mp4 log 4 4
```

## Web Visualizer & GitHub Pages

The browser visualizer lives in `web/index.html` and offloads adaptive streaming WASM scanning to a dedicated Web Worker (`web/worker.js`) so large files never block the UI thread, with throttled live progress reporting, cancellation, and instant tone-mapping re-renders from cached worker analyses.

To develop locally:

```bash
just serve          # builds web/pkg/ via wasm-pack and serves web/ on http://localhost:8080
```

GitHub Pages serves directly from `main:/docs`. Whenever you update `crates/core/`, `wasm/`, `web/index.html`, or `web/worker.js`, rebuild and sync into `docs/` before committing:

```bash
just wasm           # compiles WASM bundle into web/pkg/
just sync-web       # copies web/index.html -> docs/visualize.html, web/worker.js -> docs/worker.js, web/pkg/ -> docs/pkg/
just check-web-sync # verifies web/ and docs/ copies are identical (enforced in CI)
```

## Project Layout

```text
.
├── Cargo.toml                 # Rust workspace root (core, cli, wasm)
├── crates/
│   ├── core/                  # Shared pure-Rust, wasm32-compatible analysis engine (no external deps)
│   └── cli/                   # Native binary-visualizer CLI (2d, 3d, minimap, batch, ppm-labels)
├── wasm/                      # wasm-bindgen bridge exposing crates/core to the browser
├── web/                       # Single source of truth for the browser UI (index.html + worker.js)
├── docs/                      # GitHub Pages site (visualize.html, worker.js, pkg/, gallery.html, technique.html)
├── flake.nix                  # Nix flake (devShells.default + packages.default)
├── Justfile                   # Development, build, test, WASM sync, and video recipes
└── RECTANGLE_ANALYSIS.md      # Analysis of [60-75] byte clusters in ELF binaries
```

## Development & Testing

```bash
just build          # cargo build --workspace
just test           # cargo test --workspace (core, CLI unit + integration, WASM)
just lint           # cargo fmt --check, cargo clippy -D warnings, wasm32 target check
just fmt            # cargo fmt --all
just check-web-sync # diff -u web/index.html docs/visualize.html
just clean          # remove target/, wasm/target/, web/pkg/
```
