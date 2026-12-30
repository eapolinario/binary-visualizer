set shell := ["bash", "-euo", "pipefail", "-c"]

# Default recipe: list available recipes
default:
    @just --list

# Build Rust workspace
build:
    cargo build --workspace

# Build release CLI binary
build-release:
    cargo build --release -p binary-visualizer-cli

# Run all Rust tests across core, CLI, and WASM crates
test:
    cargo test --workspace

# Run the native CLI (pass arguments after `just run`)
run *ARGS:
    cargo run --release --quiet -p binary-visualizer-cli -- {{ARGS}}

# Build a 3D HTML visualization for a single input binary
run-3d input output_dir="." scale="log":
    mkdir -p "{{output_dir}}"
    input_basename="$(basename "{{input}}")"; \
    cargo run --release --quiet -p binary-visualizer-cli -- --mode 3d --scale "{{scale}}" -o "{{output_dir}}/${input_basename}.html" "{{input}}"

# Build an interactive minimap HTML for a single input binary
run-minimap input output_dir="." scale="log":
    mkdir -p "{{output_dir}}"
    input_basename="$(basename "{{input}}")"; \
    cargo run --release --quiet -p binary-visualizer-cli -- --mode minimap --scale "{{scale}}" -o "{{output_dir}}/${input_basename}.html" "{{input}}"

# Generate visualizations for every binary in bin_dir into out_dir
bin-ppm bin_dir out_dir scale="log" jobs="0" mode="2d":
    @test -d "{{bin_dir}}" || (echo "bin_dir '{{bin_dir}}' does not exist" >&2; exit 1)
    mkdir -p "{{out_dir}}"
    cargo run --release --quiet -p binary-visualizer-cli -- --batch-dir "{{bin_dir}}" --output-dir "{{out_dir}}" --mode "{{mode}}" --scale "{{scale}}" --jobs "{{jobs}}"

# Convert a directory of PPMs into a labeled lossless MP4 video using ffmpeg
ppm-video ppm_dir output framerate="4":
    @test -n "$(find "{{ppm_dir}}" -maxdepth 1 -name '*.ppm' -print -quit)" || (echo "No .ppm files found in {{ppm_dir}}" >&2; exit 1)
    tmp_ssa="$(mktemp --suffix=.ssa)"; \
    trap 'rm -f "$tmp_ssa"' EXIT; \
    cargo run --release --quiet -p binary-visualizer-cli -- ppm-labels --ppm-dir "{{ppm_dir}}" --framerate "{{framerate}}" --output "$tmp_ssa"; \
    ffmpeg -y -framerate "{{framerate}}" -pattern_type glob -i "{{ppm_dir}}/*.ppm" -vf "pad=iw:ih+60:0:0:black,subtitles='${tmp_ssa}'" -c:v libx264 -preset veryslow -crf 0 -pix_fmt yuv444p "{{output}}"

# Batch-generate 2D PPM frames and assemble them into a labeled MP4 video
bin-video bin_dir ppm_dir output scale="log" jobs="0" framerate="4":
    just bin-ppm "{{bin_dir}}" "{{ppm_dir}}" "{{scale}}" "{{jobs}}" 2d
    just ppm-video "{{ppm_dir}}" "{{output}}" "{{framerate}}"

# Build the WASM module into web/pkg/
wasm:
    wasm-pack build wasm --target web --out-dir ../web/pkg --no-typescript

# Sync web/ frontend and WASM artifacts into docs/
sync-web:
    cp web/index.html docs/visualize.html
    cp web/worker.js docs/worker.js
    @if [ -d web/pkg ]; then \
        mkdir -p docs/pkg; \
        cp -r web/pkg/. docs/pkg/; \
        rm -f docs/pkg/.gitignore; \
    fi

# Check that web/ frontend files and docs/ copies are in sync
check-web-sync:
    diff -u web/index.html docs/visualize.html
    diff -u web/worker.js docs/worker.js

# Verify every link in docs/gallery.html exists and no visualization HTML is orphaned
check-gallery-links:
    @set -euo pipefail; \
    listed="$(awk '/const files = \[/,/^\s*\];/' docs/gallery.html | grep -oE '"[^"]+\.html"' | tr -d '"' | LC_ALL=C sort)"; \
    actual="$(find docs -maxdepth 1 -name '*.html' -printf '%f\n' | grep -vxE 'index\.html|gallery\.html|technique\.html|visualize\.html' | LC_ALL=C sort)"; \
    diff -u <(printf '%s\n' "$actual") <(printf '%s\n' "$listed"); \
    for f in visualize.html gallery.html technique.html linux-amd64-binaries.mp4 llm-models.mp4 worker.js pkg/binary_visualizer_wasm.js pkg/binary_visualizer_wasm_bg.wasm; do \
        test -f "docs/$f" || { echo "Missing docs/$f" >&2; exit 1; }; \
    done; \
    echo "Gallery links verified ($(printf '%s\n' "$listed" | wc -l) files, 0 broken, 0 orphaned)."

# Build WASM and start a local dev server for web/
serve: wasm
    @echo "Serving at http://localhost:8080"
    miniserve -p 8080 --index index.html web

# Format Rust sources
fmt:
    cargo fmt --all

# Lint Rust workspace and verify formatting + WASM target
lint:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo check -p binary-visualizer-wasm --target wasm32-unknown-unknown

# Clean build artifacts
clean:
    rm -rf target wasm/target web/pkg
