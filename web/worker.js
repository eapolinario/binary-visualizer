import init, {
  PairScanner,
  TripletScanner,
  MinimapScanner,
} from "./pkg/binary_visualizer_wasm.js";

const INITIAL_CHUNK_SIZE = 512 * 1024; // 512 KiB — fits per-core L2 on most CPUs
const MIN_CHUNK_SIZE = 256 * 1024;     // 256 KiB — avoids excessive File.slice IPC
const MAX_CHUNK_SIZE = 4 * 1024 * 1024; // 4 MiB — ceiling for large-L2 / high-IPC systems
const TARGET_MAX_CHUNK_MS = 60;         // keep per-chunk work responsive
const PROGRESS_INTERVAL_MS = 50;        // throttle progress posts (~20 updates/sec max)

const wasmInit = init();

// Cached analysis for the most recently processed (fileId, mode, param)
// so changing tone-mapping scale re-renders instantaneously without re-scanning.
let cached = null;

function freeCached() {
  if (cached && cached.analysis) {
    cached.analysis.free();
  }
  cached = null;
}

function emitResult(requestId, mode, scale, analysis) {
  if (mode === "2d") {
    const pixels = analysis.render_rgba(scale);
    self.postMessage(
      {
        type: "result",
        requestId,
        mode,
        scale,
        pixels,
        fileSize: analysis.file_size(),
        uniquePairs: analysis.unique_pairs(),
        maxCount: analysis.max_count(),
      },
      [pixels.buffer]
    );
  } else if (mode === "3d") {
    const points = analysis.pack_points(scale);
    self.postMessage(
      {
        type: "result",
        requestId,
        mode,
        scale,
        points,
        fileSize: analysis.file_size(),
        uniqueTriplets: analysis.unique_triplets(),
        maxCount: analysis.max_count(),
      },
      [points.buffer]
    );
  } else {
    const brightness = analysis.brightness(scale);
    const freq = analysis.freq();
    const bins = new Array(256);
    const transfer = [brightness.buffer, freq.buffer];
    for (let b = 0; b < 256; b++) {
      if (freq[b] > 0) {
        const byteBins = analysis.bins_for_byte(b);
        bins[b] = byteBins;
        transfer.push(byteBins.buffer);
      } else {
        bins[b] = null;
      }
    }
    self.postMessage(
      {
        type: "result",
        requestId,
        mode,
        scale,
        brightness,
        freq,
        bins,
        fileSize: analysis.file_size(),
        uniqueBytes: analysis.unique_bytes(),
        maxCount: analysis.max_count(),
        numBins: analysis.num_bins(),
      },
      transfer
    );
  }
}

self.addEventListener("message", async (event) => {
  const msg = event.data;
  if (!msg || msg.type !== "analyze") return;

  const { requestId, fileId, file, mode, scale, maxPoints, numBins } = msg;

  try {
    await wasmInit;
  } catch (err) {
    self.postMessage({
      type: "wasm-error",
      requestId,
      message: String(err),
    });
    return;
  }

  // Fast path: reuse cached analysis when only tone-mapping scale changed
  const cacheParam = mode === "3d" ? maxPoints : mode === "minimap" ? numBins : 0;
  if (
    cached &&
    cached.fileId === fileId &&
    cached.mode === mode &&
    cached.param === cacheParam
  ) {
    try {
      emitResult(requestId, mode, scale, cached.analysis);
    } catch (err) {
      self.postMessage({
        type: "error",
        requestId,
        message: String(err),
      });
    }
    return;
  }

  freeCached();

  let scanner = null;
  try {
    const total = file.size;
    if (mode === "2d") {
      scanner = new PairScanner();
    } else if (mode === "3d") {
      scanner = new TripletScanner();
    } else {
      scanner = new MinimapScanner(total, numBins);
    }

    self.postMessage({
      type: "progress",
      requestId,
      phase: "scanning",
      loaded: 0,
      total,
    });

    let chunkSize = INITIAL_CHUNK_SIZE;
    let bestRate = 0;
    let bestChunkSize = INITIAL_CHUNK_SIZE;
    let probing = true;
    let lastProgressAt = performance.now();

    for (let offset = 0; offset < total; ) {
      const end = Math.min(offset + chunkSize, total);
      const len = end - offset;
      const t0 = performance.now();
      const buf = await file.slice(offset, end).arrayBuffer();
      scanner.push(new Uint8Array(buf));
      const now = performance.now();
      const dt = now - t0;
      offset = end;

      // Adapt chunk size on full chunks: probe upward while throughput improves
      // and chunk latency stays low; step back on cache-spill drop or high latency.
      if (len === chunkSize && offset < total) {
        if (dt > TARGET_MAX_CHUNK_MS && chunkSize > MIN_CHUNK_SIZE) {
          chunkSize = Math.max(MIN_CHUNK_SIZE, chunkSize >> 1);
          probing = false;
        } else if (probing) {
          const rate = len / Math.max(dt, 0.01);
          if (bestRate === 0) {
            bestRate = rate;
            bestChunkSize = chunkSize;
            if (dt < TARGET_MAX_CHUNK_MS / 2 && chunkSize < MAX_CHUNK_SIZE) {
              chunkSize = Math.min(MAX_CHUNK_SIZE, chunkSize * 2);
            } else {
              probing = false;
            }
          } else if (rate > bestRate * 1.05) {
            bestRate = rate;
            bestChunkSize = chunkSize;
            if (dt < TARGET_MAX_CHUNK_MS / 2 && chunkSize < MAX_CHUNK_SIZE) {
              chunkSize = Math.min(MAX_CHUNK_SIZE, chunkSize * 2);
            } else {
              probing = false;
            }
          } else {
            chunkSize = bestChunkSize;
            probing = false;
          }
        }
      }

      if (offset === total || now - lastProgressAt >= PROGRESS_INTERVAL_MS) {
        lastProgressAt = now;
        self.postMessage({
          type: "progress",
          requestId,
          phase: "scanning",
          loaded: offset,
          total,
        });
      }
    }

    self.postMessage({
      type: "progress",
      requestId,
      phase: "finalizing",
      loaded: total,
      total,
    });

    const finishedScanner = scanner;
    scanner = null; // finish() consumes the WASM scanner handle
    const analysis =
      mode === "3d"
        ? finishedScanner.finish(maxPoints)
        : finishedScanner.finish();

    cached = { fileId, mode, param: cacheParam, analysis };
    emitResult(requestId, mode, scale, analysis);
  } catch (err) {
    if (scanner) {
      scanner.free();
    }
    self.postMessage({
      type: "error",
      requestId,
      message: String(err),
    });
  }
});
