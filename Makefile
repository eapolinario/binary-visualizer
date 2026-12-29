INPUT ?=
OUTPUT ?= output.ppm
OUTPUT_DIR ?= .
SCALE ?= log
MODE ?= 2d
BIN_DIR ?=
BIN_JOBS ?= 0
PPM_DIR ?=
PPM_VIDEO_OUTPUT ?=
PPM_FRAMERATE ?= 4

CLI = cargo run --release --quiet -p binary-visualizer-cli --

.PHONY: build run run-3d run-minimap test lint fmt ppm-video bin-ppm bin-video wasm wasm-test sync-web check-web-sync serve clean

build:
	cargo build --release --workspace

# Build a PPM (or HTML for 3d/minimap) for a single input binary.
run:
	@if [ -z "$(INPUT)" ]; then \
		echo "Usage: make run INPUT=/path/to/binary [OUTPUT=output.ppm SCALE=log MODE=2d]"; \
		exit 1; \
	fi
	$(CLI) --mode $(MODE) --scale $(SCALE) -o "$(OUTPUT)" "$(INPUT)"

# Build a 3D HTML visualization for a single input binary.
# Uses OUTPUT_DIR instead of OUTPUT, and derives filename from INPUT.
run-3d:
	@if [ -z "$(INPUT)" ]; then \
		echo "Usage: make run-3d INPUT=/path/to/binary [OUTPUT_DIR=. SCALE=log]"; \
		exit 1; \
	fi
	@mkdir -p "$(OUTPUT_DIR)"
	@input_basename=$$(basename "$(INPUT)"); \
	output_file="$(OUTPUT_DIR)/$${input_basename}.html"; \
	$(CLI) --mode 3d --scale $(SCALE) -o "$$output_file" "$(INPUT)"

# Build an interactive minimap HTML for a single input binary.
# Uses OUTPUT_DIR instead of OUTPUT, and derives filename from INPUT.
run-minimap:
	@if [ -z "$(INPUT)" ]; then \
		echo "Usage: make run-minimap INPUT=/path/to/binary [OUTPUT_DIR=. SCALE=log]"; \
		exit 1; \
	fi
	@mkdir -p "$(OUTPUT_DIR)"
	@input_basename=$$(basename "$(INPUT)"); \
	output_file="$(OUTPUT_DIR)/$${input_basename}.html"; \
	$(CLI) --mode minimap --scale $(SCALE) -o "$$output_file" "$(INPUT)"

test:
	cargo test --workspace

fmt:
	cargo fmt --all

lint:
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets -- -D warnings

# Convert a directory of PPMs to an MP4 using ffmpeg.
ppm-video:
	@if [ -z "$(PPM_DIR)" ]; then \
		echo "PPM_DIR is required. Pass PPM_DIR=/path/to/dir"; \
		exit 1; \
	fi
	@if [ -z "$(PPM_VIDEO_OUTPUT)" ]; then \
		echo "PPM_VIDEO_OUTPUT is required and should be a full path to the mp4 output"; \
		exit 1; \
	fi
	@if [ -z "$$(find "$(PPM_DIR)" -maxdepth 1 -name '*.ppm' -print -quit)" ]; then \
		echo "No .ppm files found in $(PPM_DIR)"; \
		exit 1; \
	fi
	@tmp_ssa=$$(mktemp --suffix=.ssa); \
	$(CLI) ppm-labels --ppm-dir "$(PPM_DIR)" --framerate $(PPM_FRAMERATE) --output "$$tmp_ssa"; \
	ffmpeg -y -framerate $(PPM_FRAMERATE) -pattern_type glob -i '$(PPM_DIR)/*.ppm' -vf "pad=iw:ih+60:0:0:black,subtitles='$$tmp_ssa'" -c:v libx264 -preset veryslow -crf 0 -pix_fmt yuv444p "$(PPM_VIDEO_OUTPUT)"; \
	rm -f "$$tmp_ssa"

# Build WASM module and copy into web/ for serving.
wasm:
	wasm-pack build wasm --target web --out-dir ../web/pkg --no-typescript

# Run Rust unit tests for the WASM crate.
wasm-test:
	cargo test -p binary-visualizer-wasm

# Sync web/ frontend and WASM artifacts into docs/.
sync-web:
	cp web/index.html docs/visualize.html
	@if [ -d web/pkg ]; then \
		mkdir -p docs/pkg; \
		cp -r web/pkg/. docs/pkg/; \
		rm -f docs/pkg/.gitignore; \
	fi

# Check that web/index.html and docs/visualize.html are in sync.
check-web-sync:
	diff -u web/index.html docs/visualize.html

# Start a local dev server for the web visualizer.
serve: wasm
	@echo "Serving at http://localhost:8080"
	miniserve -p 8080 --index index.html web

# For every binary in BIN_DIR, generate a visualization in PPM_DIR.
bin-ppm:
	@if [ -z "$(BIN_DIR)" ]; then \
		echo "Usage: make bin-ppm BIN_DIR=/path/to/bin_dir PPM_DIR=/path/to/ppm_dir [SCALE=log BIN_JOBS=0 MODE=2d]"; \
		exit 1; \
	fi
	@if [ ! -d "$(BIN_DIR)" ]; then \
		echo "BIN_DIR '$(BIN_DIR)' does not exist"; \
		exit 1; \
	fi
	@if [ -z "$$(find -L "$(BIN_DIR)" -maxdepth 1 -type f -print -quit)" ]; then \
		echo "No files found in $(BIN_DIR)"; \
		exit 1; \
	fi
	@if [ -z "$(PPM_DIR)" ]; then \
		echo "PPM_DIR is required for bin-ppm"; \
		exit 1; \
	fi
	mkdir -p "$(PPM_DIR)"
	$(CLI) --batch-dir "$(BIN_DIR)" --output-dir "$(PPM_DIR)" --mode $(MODE) --scale $(SCALE) --jobs $(BIN_JOBS)

# For every binary in BIN_DIR, generate a PPM and assemble them into a video.
bin-video:
	$(MAKE) --no-print-directory bin-ppm BIN_DIR="$(BIN_DIR)" PPM_DIR="$(PPM_DIR)" SCALE=$(SCALE) BIN_JOBS=$(BIN_JOBS) MODE=2d
	$(MAKE) --no-print-directory ppm-video PPM_DIR="$(PPM_DIR)" PPM_VIDEO_OUTPUT="$(if $(PPM_VIDEO_OUTPUT),$(PPM_VIDEO_OUTPUT),$(abspath $(PPM_DIR))/output.mp4)"

clean:
	rm -rf target wasm/target web/pkg
