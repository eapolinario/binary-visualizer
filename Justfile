# Default recipe: list available recipes
default:
    @just --list

# Build Rust workspace
build:
    cargo build --workspace

# Run all test suites (Rust and Python)
test: test-rust test-py

# Run Rust tests
test-rust:
    cargo test --workspace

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
    cargo fmt --all
    uv run ruff format .

# Lint Rust and Python sources
lint:
    cargo clippy --workspace --all-targets -- -D warnings
    uv run ruff check visualize.py tests/test_visualize.py

# Clean build artifacts
clean:
    rm -rf target wasm/target web/pkg
