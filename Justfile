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

# Build the WASM module into web/pkg/
wasm:
    wasm-pack build wasm --target web --out-dir ../web/pkg --no-typescript

# Sync web/ frontend and WASM artifacts into docs/
sync-web:
    cp web/index.html docs/visualize.html
    @if [ -d web/pkg ]; then \
        mkdir -p docs/pkg; \
        cp -r web/pkg/. docs/pkg/; \
        rm -f docs/pkg/.gitignore; \
    fi

# Check that web/index.html and docs/visualize.html are in sync
check-web-sync:
    diff -u web/index.html docs/visualize.html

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
