# Binary Visualizer

Implementation of the byte-pair heatmap idea from [Binary Visualizer by binji](https://www.youtube.com/watch?v=4bM3Gut1hIk). 

Point it at a binary, it renders a 256x256 grayscale PPM where each pixel represents how often a byte is followed by another. 

- Input: any binary file.
- Output: ASCII PPM heatmap with optional tone mapping (`log`, `sqrt`, or `linear`).
- Extras: Make targets to batch process directories and stitch frames into labeled videos.

## Quickstart

Requirements: Rust toolchain (or Nix with flakes enabled), plus `ffmpeg` if you want to build videos.

### Nix dev shell & package

```bash
nix develop        # or: direnv allow
just build         # builds crates/core, crates/cli, and wasm
just test          # runs Rust workspace tests (core, CLI, WASM)
just wasm          # compiles WASM bundle into web/pkg/
just sync-web      # syncs web/index.html and web/pkg/ into docs/
just serve         # builds WASM and serves web/ on http://localhost:8080
```

Build or run the native `binary-visualizer` CLI directly:

```bash
nix build          # produces ./result/bin/binary-visualizer
make run INPUT=/path/to/binary OUTPUT=output.ppm SCALE=log
make run-3d INPUT=/path/to/binary OUTPUT_DIR=. SCALE=log
make run-minimap INPUT=/path/to/binary OUTPUT_DIR=. SCALE=log
```

Or invoke `binary-visualizer` directly:

```bash
cargo run --release -p binary-visualizer-cli -- --mode 2d -o out.ppm /path/to/binary
cargo run --release -p binary-visualizer-cli -- --mode 3d -o out.html /path/to/binary
cargo run --release -p binary-visualizer-cli -- --mode minimap -o minimap.html /path/to/binary
cargo run --release -p binary-visualizer-cli -- --batch-dir /bin --output-dir /tmp/frames --mode 2d --jobs 0
```

Tone-mapping options:

- `log` (default): boosts rare pairs.
- `sqrt`: softer contrast.
- `linear`: raw counts.

## Examples Gallery

View interactive 3D visualizations of **770+ binaries** across **20+ architectures**:

**[Browse Examples Gallery →](https://eapolinario.github.io/binary-visualizer/)**

The gallery includes visualizations from multiple platforms and ISAs:

| Platform | Architectures |
|----------|---------------|
| **Linux** | x86_64, aarch64, x86, Alpha, MIPS, PowerPC, SPARC, s390, SuperH4, PA-RISC, IA-64 |
| **macOS/iOS** | x86_64, aarch64, x86, PPC, ARM (various) |
| **Windows** | x86_64, x86, ARMv7 |
| **BSD** | FreeBSD, NetBSD, OpenBSD (x86_64) |
| **Other** | Solaris (SPARC, x86), HP-UX (IA-64), Haiku, Cygwin |

Use the search feature to find specific binaries or filter by architecture (e.g., search `alpha` or `sparc`).

## 3D Visualization

Generate an **interactive 3D visualization** by scanning byte **triplets** instead of pairs:

```bash
make run-3d INPUT=/path/to/binary OUTPUT_DIR=. SCALE=log
```

This creates a lightweight standalone Three.js HTML file with a 3D scatter plot where each point represents a byte triplet `[x, y, z]`. The visualization shows only triplets that actually occur in the file, making it easy to spot patterns. The output filename is automatically derived from the input filename.

**Example:**
```bash
# Visualize /bin/ls in 3D - creates ./ls.html
make run-3d INPUT=/bin/ls OUTPUT_DIR=. SCALE=log
# Open ls.html in your browser
```

**Features:**
- **Interactive rotation**: Click and drag to rotate the 3D space
- **Zoom**: Scroll to zoom in/out
- **Color coding**: Viridis colorscale from dark (rare) to bright (frequent)
- **Sparse representation**: Only non-zero triplets are shown

**Interpreting the output:**
- **Clusters**: Dense regions indicate frequently co-occurring byte sequences
- **Color**: Brighter yellow/green = more frequent triplets
- **Distribution**: Spread shows variety of 3-byte patterns in the file
- **Axis positions**:
  - X-axis: First byte of triplet
  - Y-axis: Second byte
  - Z-axis: Third byte

**Use cases:**
- **Executable analysis**: Detect x86 instruction sequences (opcodes often 2-3 bytes)
- **Format fingerprinting**: Identify file format structures by triplet clusters
- **Compression detection**: Encrypted/compressed files show uniform distribution
- **Pattern comparison**: Overlay multiple files to compare code patterns
- **Malware analysis**: Identify unusual byte sequence patterns

## Batch processing and videos

Generate PPM frames for every file in a directory:

```bash
make bin-ppm BIN_DIR=/path/to/bin_dir PPM_DIR=/tmp/ppm_frames SCALE=log BIN_JOBS=4
```

Parameters:
- `BIN_DIR`: Directory containing binary files to process (required)
- `PPM_DIR`: Output directory for generated PPM files (required)
- `SCALE`: Tone-mapping mode (`log`, `sqrt`, or `linear`, default: `log`)
- `BIN_JOBS`: Number of parallel worker threads (`0` = auto CPU count, `1` = sequential, default: `0`)
- `MODE`: Visualization mode (`2d`, `3d`, or `minimap`, default: `2d`)

**Note:** When using `MODE=3d` or `MODE=minimap`, output files will be `.html` instead of `.ppm`.

## Video generation

Convert a directory of PPM files into an MP4 video with labeled frames:

```bash
make ppm-video PPM_DIR=/tmp/ppm_frames PPM_VIDEO_OUTPUT=/tmp/output.mp4 PPM_FRAMERATE=4
```

Parameters:
- `PPM_DIR`: Directory containing `.ppm` files (required)
- `PPM_VIDEO_OUTPUT`: Full path to output MP4 file (required)
- `PPM_FRAMERATE`: Frames per second (default: `4`)

**Requirements:** `ffmpeg` must be installed.

## All-in-one: Batch processing + video

Generate PPM frames for all binaries in a directory and assemble them into a video:

```bash
make bin-video BIN_DIR=/bin PPM_DIR=/tmp/ppm_frames PPM_VIDEO_OUTPUT=/tmp/binaries.mp4 SCALE=log BIN_JOBS=4
```

This is equivalent to running `bin-ppm` followed by `ppm-video`. Accepts all parameters from both targets.

