# Default recipe: list available recipes
default:
    @just --list

# Build Rust workspace (or WASM crate if root Cargo.toml is not present)
build:
    @if [ -f Cargo.toml ]; then \
        cargo build --workspace; \
    else \
        cargo build --manifest-path wasm/Cargo.toml; \
    fi

# Run all test suites (Rust and Python)
test: test-rust test-py

# Run Rust tests
test-rust:
    @if [ -f Cargo.toml ]; then \
        cargo test --workspace; \
    else \
        cargo test --manifest-path wasm/Cargo.toml; \
    fi

# Run Python tests
test-py:
    PYTHONPATH=. uv run --with pytest --with plotly --with tqdm pytest tests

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
    python3 -m http.server 8080 --directory web

# Format Rust and Python sources
fmt:
    @if [ -f Cargo.toml ]; then \
        cargo fmt --all; \
    else \
        cargo fmt --manifest-path wasm/Cargo.toml; \
    fi
    uv run ruff format .

# Lint Rust and Python sources
lint:
    @if [ -f Cargo.toml ]; then \
        cargo clippy --workspace --all-targets -- -D warnings; \
    else \
        cargo clippy --manifest-path wasm/Cargo.toml --all-targets; \
    fi
    uv run ruff check

# Clean build artifacts
clean:
    rm -rf target wasm/target web/pkg
