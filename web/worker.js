import init, {
  PairScanner,
  TripletScanner,
  MinimapScanner,
} from "./pkg/binary_visualizer_wasm.js";

const CHUNK_SIZE = 4 * 1024 * 1024; // 4 MiB streaming chunks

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

    for (let offset = 0; offset < total; offset += CHUNK_SIZE) {
      const end = Math.min(offset + CHUNK_SIZE, total);
      const buf = await file.slice(offset, end).arrayBuffer();
      scanner.push(new Uint8Array(buf));
      self.postMessage({
        type: "progress",
        requestId,
        phase: "scanning",
        loaded: end,
        total,
      });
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
