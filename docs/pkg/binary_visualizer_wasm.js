/**
 * Cached minimap bin data allowing instant re-rendering across scales.
 */
export class MinimapAnalysisWasm {
    static __wrap(ptr) {
        const obj = Object.create(MinimapAnalysisWasm.prototype);
        obj.__wbg_ptr = ptr;
        MinimapAnalysisWasmFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        MinimapAnalysisWasmFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_minimapanalysiswasm_free(ptr, 0);
    }
    /**
     * @param {number} byte_val
     * @returns {Float64Array}
     */
    bins_for_byte(byte_val) {
        const ret = wasm.minimapanalysiswasm_bins_for_byte(this.__wbg_ptr, byte_val);
        var v1 = getArrayF64FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
        return v1;
    }
    /**
     * @param {number} scale
     * @returns {Uint8Array}
     */
    brightness(scale) {
        const ret = wasm.minimapanalysiswasm_brightness(this.__wbg_ptr, scale);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * @returns {number}
     */
    file_size() {
        const ret = wasm.minimapanalysiswasm_file_size(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {Float64Array}
     */
    freq() {
        const ret = wasm.minimapanalysiswasm_freq(this.__wbg_ptr);
        var v1 = getArrayF64FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
        return v1;
    }
    /**
     * @returns {number}
     */
    max_count() {
        const ret = wasm.minimapanalysiswasm_max_count(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    num_bins() {
        const ret = wasm.minimapanalysiswasm_num_bins(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    unique_bytes() {
        const ret = wasm.minimapanalysiswasm_unique_bytes(this.__wbg_ptr);
        return ret >>> 0;
    }
}
if (Symbol.dispose) MinimapAnalysisWasm.prototype[Symbol.dispose] = MinimapAnalysisWasm.prototype.free;

/**
 * Single-pass byte-frequency and positional-bin minimap result.
 */
export class MinimapResult {
    static __wrap(ptr) {
        const obj = Object.create(MinimapResult.prototype);
        obj.__wbg_ptr = ptr;
        MinimapResultFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        MinimapResultFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_minimapresult_free(ptr, 0);
    }
    /**
     * Positional bin counts for `byte_val` (empty if absent, otherwise length `num_bins`).
     * @param {number} byte_val
     * @returns {Float64Array}
     */
    bins_for_byte(byte_val) {
        const ret = wasm.minimapresult_bins_for_byte(this.__wbg_ptr, byte_val);
        var v1 = getArrayF64FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
        return v1;
    }
    /**
     * Grayscale brightness values (length 256) for byte rows `0x00..=0xFF`.
     * @returns {Uint8Array}
     */
    brightness() {
        const ret = wasm.minimapresult_brightness(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * @returns {number}
     */
    file_size() {
        const ret = wasm.minimapresult_file_size(this.__wbg_ptr);
        return ret;
    }
    /**
     * Frequency counts (length 256) for byte values `0x00..=0xFF`.
     * @returns {Float64Array}
     */
    freq() {
        const ret = wasm.minimapresult_freq(this.__wbg_ptr);
        var v1 = getArrayF64FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
        return v1;
    }
    /**
     * @returns {number}
     */
    max_count() {
        const ret = wasm.minimapresult_max_count(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    num_bins() {
        const ret = wasm.minimapresult_num_bins(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    unique_bytes() {
        const ret = wasm.minimapresult_unique_bytes(this.__wbg_ptr);
        return ret >>> 0;
    }
}
if (Symbol.dispose) MinimapResult.prototype[Symbol.dispose] = MinimapResult.prototype.free;

/**
 * Streaming byte-frequency and positional-bin accumulator exposed to Web Workers.
 */
export class MinimapScanner {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        MinimapScannerFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_minimapscanner_free(ptr, 0);
    }
    /**
     * @returns {MinimapAnalysisWasm}
     */
    finish() {
        const ptr = this.__destroy_into_raw();
        const ret = wasm.minimapscanner_finish(ptr);
        return MinimapAnalysisWasm.__wrap(ret);
    }
    /**
     * @param {number} file_size
     * @param {number} num_bins
     */
    constructor(file_size, num_bins) {
        const ret = wasm.minimapscanner_new(file_size, num_bins);
        this.__wbg_ptr = ret;
        MinimapScannerFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * @param {Uint8Array | number[]} chunk
     */
    push(chunk) {
        const ptr0 = passArray8ToWasm0(chunk, wasm.__wbindgen_malloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.minimapscanner_push(this.__wbg_ptr, ptr0, len0);
    }
}
if (Symbol.dispose) MinimapScanner.prototype[Symbol.dispose] = MinimapScanner.prototype.free;

/**
 * Cached 2D pair counts allowing instant re-rendering across tone-mapping scales.
 */
export class PairAnalysisWasm {
    static __wrap(ptr) {
        const obj = Object.create(PairAnalysisWasm.prototype);
        obj.__wbg_ptr = ptr;
        PairAnalysisWasmFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        PairAnalysisWasmFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_pairanalysiswasm_free(ptr, 0);
    }
    /**
     * @returns {number}
     */
    file_size() {
        const ret = wasm.pairanalysiswasm_file_size(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    max_count() {
        const ret = wasm.pairanalysiswasm_max_count(this.__wbg_ptr);
        return ret;
    }
    /**
     * @param {number} scale
     * @returns {Uint8Array}
     */
    render_rgba(scale) {
        const ret = wasm.pairanalysiswasm_render_rgba(this.__wbg_ptr, scale);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * @returns {number}
     */
    unique_pairs() {
        const ret = wasm.pairanalysiswasm_unique_pairs(this.__wbg_ptr);
        return ret;
    }
}
if (Symbol.dispose) PairAnalysisWasm.prototype[Symbol.dispose] = PairAnalysisWasm.prototype.free;

/**
 * Single-pass 2D byte-pair visualization result with JS-safe `f64` stats.
 */
export class PairResult {
    static __wrap(ptr) {
        const obj = Object.create(PairResult.prototype);
        obj.__wbg_ptr = ptr;
        PairResultFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        PairResultFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_pairresult_free(ptr, 0);
    }
    /**
     * @returns {number}
     */
    file_size() {
        const ret = wasm.pairresult_file_size(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    max_count() {
        const ret = wasm.pairresult_max_count(this.__wbg_ptr);
        return ret;
    }
    /**
     * RGBA pixel buffer (`256 * 256 * 4` bytes) ready for an `ImageData`.
     * @returns {Uint8Array}
     */
    pixels() {
        const ret = wasm.pairresult_pixels(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * @returns {number}
     */
    unique_pairs() {
        const ret = wasm.pairresult_unique_pairs(this.__wbg_ptr);
        return ret;
    }
}
if (Symbol.dispose) PairResult.prototype[Symbol.dispose] = PairResult.prototype.free;

/**
 * Streaming 2D byte-pair accumulator exposed to Web Workers.
 */
export class PairScanner {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        PairScannerFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_pairscanner_free(ptr, 0);
    }
    /**
     * @returns {PairAnalysisWasm}
     */
    finish() {
        const ptr = this.__destroy_into_raw();
        const ret = wasm.pairscanner_finish(ptr);
        return PairAnalysisWasm.__wrap(ret);
    }
    constructor() {
        const ret = wasm.pairscanner_new();
        this.__wbg_ptr = ret;
        PairScannerFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * @param {Uint8Array | number[]} chunk
     */
    push(chunk) {
        const ptr0 = passArray8ToWasm0(chunk, wasm.__wbindgen_malloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.pairscanner_push(this.__wbg_ptr, ptr0, len0);
    }
}
if (Symbol.dispose) PairScanner.prototype[Symbol.dispose] = PairScanner.prototype.free;

/**
 * Cached 3D triplet top-K entries allowing instant re-rendering across scales.
 */
export class TripletAnalysisWasm {
    static __wrap(ptr) {
        const obj = Object.create(TripletAnalysisWasm.prototype);
        obj.__wbg_ptr = ptr;
        TripletAnalysisWasmFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        TripletAnalysisWasmFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_tripletanalysiswasm_free(ptr, 0);
    }
    /**
     * @returns {number}
     */
    file_size() {
        const ret = wasm.tripletanalysiswasm_file_size(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    max_count() {
        const ret = wasm.tripletanalysiswasm_max_count(this.__wbg_ptr);
        return ret;
    }
    /**
     * @param {number} scale
     * @returns {Float32Array}
     */
    pack_points(scale) {
        const ret = wasm.tripletanalysiswasm_pack_points(this.__wbg_ptr, scale);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @returns {number}
     */
    unique_triplets() {
        const ret = wasm.tripletanalysiswasm_unique_triplets(this.__wbg_ptr);
        return ret;
    }
}
if (Symbol.dispose) TripletAnalysisWasm.prototype[Symbol.dispose] = TripletAnalysisWasm.prototype.free;

/**
 * Single-pass 3D byte-triplet visualization result with JS-safe `f64` stats.
 */
export class TripletResult {
    static __wrap(ptr) {
        const obj = Object.create(TripletResult.prototype);
        obj.__wbg_ptr = ptr;
        TripletResultFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        TripletResultFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_tripletresult_free(ptr, 0);
    }
    /**
     * @returns {number}
     */
    file_size() {
        const ret = wasm.tripletresult_file_size(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    max_count() {
        const ret = wasm.tripletresult_max_count(this.__wbg_ptr);
        return ret;
    }
    /**
     * Packed `[x, y, z, brightness_0_to_1, ...]` points for Three.js.
     * @returns {Float32Array}
     */
    points() {
        const ret = wasm.tripletresult_points(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @returns {number}
     */
    unique_triplets() {
        const ret = wasm.tripletresult_unique_triplets(this.__wbg_ptr);
        return ret;
    }
}
if (Symbol.dispose) TripletResult.prototype[Symbol.dispose] = TripletResult.prototype.free;

/**
 * Streaming 3D byte-triplet accumulator exposed to Web Workers.
 */
export class TripletScanner {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        TripletScannerFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_tripletscanner_free(ptr, 0);
    }
    /**
     * @param {number} max_points
     * @returns {TripletAnalysisWasm}
     */
    finish(max_points) {
        const val1 = +max_points;
        const ptr = this.__destroy_into_raw();
        const ret = wasm.tripletscanner_finish(ptr, val1);
        return TripletAnalysisWasm.__wrap(ret);
    }
    constructor() {
        const ret = wasm.tripletscanner_new();
        this.__wbg_ptr = ret;
        TripletScannerFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * @param {Uint8Array | number[]} chunk
     */
    push(chunk) {
        const ptr0 = passArray8ToWasm0(chunk, wasm.__wbindgen_malloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.tripletscanner_push(this.__wbg_ptr, ptr0, len0);
    }
}
if (Symbol.dispose) TripletScanner.prototype[Symbol.dispose] = TripletScanner.prototype.free;

/**
 * Analyze byte frequencies and positional bins in one pass.
 * `num_bins` is clamped to at least 1.
 * @param {Uint8Array | number[]} data
 * @param {number} scale
 * @param {number} num_bins
 * @returns {MinimapResult}
 */
export function analyze_minimap_wasm(data, scale, num_bins) {
    const val2 = +scale;
    const val3 = +num_bins;
    const ptr0 = passArray8ToWasm0(data, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.analyze_minimap_wasm(ptr0, len0, val2, val3);
    return MinimapResult.__wrap(ret);
}

/**
 * Analyze consecutive byte pairs and render a 256x256 RGBA image in one pass.
 * @param {Uint8Array | number[]} data
 * @param {number} scale
 * @returns {PairResult}
 */
export function analyze_pairs_wasm(data, scale) {
    const val2 = +scale;
    const ptr0 = passArray8ToWasm0(data, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.analyze_pairs_wasm(ptr0, len0, val2);
    return PairResult.__wrap(ret);
}

/**
 * Analyze consecutive byte triplets and pack point-cloud floats in one pass.
 * @param {Uint8Array | number[]} data
 * @param {number} scale
 * @param {number} max_points
 * @returns {TripletResult}
 */
export function analyze_triplets_wasm(data, scale, max_points) {
    const val2 = +scale;
    const val3 = +max_points;
    const ptr0 = passArray8ToWasm0(data, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.analyze_triplets_wasm(ptr0, len0, val2, val3);
    return TripletResult.__wrap(ret);
}

/**
 * Return basic stats about the file: [file_size, unique_pairs, max_count].
 * @param {Uint8Array | number[]} data
 * @returns {Uint32Array}
 */
export function file_stats(data) {
    const ptr0 = passArray8ToWasm0(data, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.file_stats(ptr0, len0);
    var v2 = getArrayU32FromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v2;
}

/**
 * Scan byte triplets and return packed [x, y, z, brightness, ...] as f32.
 * Keeps at most `max_points` triplets (highest frequency first).
 * @param {Uint8Array | number[]} data
 * @param {number} scale
 * @param {number} max_points
 * @returns {Float32Array}
 */
export function triplet_data(data, scale, max_points) {
    const val2 = +scale;
    const val3 = +max_points;
    const ptr0 = passArray8ToWasm0(data, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.triplet_data(ptr0, len0, val2, val3);
    var v4 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v4;
}

/**
 * Return stats for triplet mode: [file_size, unique_triplets, max_count].
 * @param {Uint8Array | number[]} data
 * @returns {Uint32Array}
 */
export function triplet_stats(data) {
    const ptr0 = passArray8ToWasm0(data, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.triplet_stats(ptr0, len0);
    var v2 = getArrayU32FromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v2;
}

/**
 * Accepts raw file bytes and a scale mode (0=log, 1=sqrt, 2=linear).
 * Returns RGBA pixel data (256 * 256 * 4 bytes) ready for an ImageData.
 * @param {Uint8Array | number[]} data
 * @param {number} scale
 * @returns {Uint8Array}
 */
export function visualize(data, scale) {
    const val2 = +scale;
    const ptr0 = passArray8ToWasm0(data, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.visualize(ptr0, len0, val2);
    var v3 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
    return v3;
}
function __wbg_get_imports() {
    const import0 = {
        __proto__: null,
        __wbg___wbindgen_throw_4c88d8bf264fd984: function(arg0, arg1) {
            throw new Error(getStringFromWasm0(arg0, arg1));
        },
        __wbindgen_init_externref_table: function() {
            const table = wasm.__wbindgen_externrefs;
            table.set(0, undefined);
            table.set(1024, undefined);
            table.set(1025, null);
            table.set(1026, true);
            table.set(1027, false);
        },
    };
    return {
        __proto__: null,
        "./binary_visualizer_wasm_bg.js": import0,
    };
}

const MinimapAnalysisWasmFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_minimapanalysiswasm_free(ptr, 1));
const MinimapResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_minimapresult_free(ptr, 1));
const MinimapScannerFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_minimapscanner_free(ptr, 1));
const PairAnalysisWasmFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_pairanalysiswasm_free(ptr, 1));
const PairResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_pairresult_free(ptr, 1));
const PairScannerFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_pairscanner_free(ptr, 1));
const TripletAnalysisWasmFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_tripletanalysiswasm_free(ptr, 1));
const TripletResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_tripletresult_free(ptr, 1));
const TripletScannerFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_tripletscanner_free(ptr, 1));

function getArrayF32FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getFloat32ArrayMemory0().subarray(ptr / 4, ptr / 4 + len);
}

function getArrayF64FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getFloat64ArrayMemory0().subarray(ptr / 8, ptr / 8 + len);
}

function getArrayU32FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint32ArrayMemory0().subarray(ptr / 4, ptr / 4 + len);
}

function getArrayU8FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint8ArrayMemory0().subarray(ptr / 1, ptr / 1 + len);
}

let cachedFloat32ArrayMemory0 = null;
function getFloat32ArrayMemory0() {
    if (cachedFloat32ArrayMemory0 === null || cachedFloat32ArrayMemory0.byteLength === 0) {
        cachedFloat32ArrayMemory0 = new Float32Array(wasm.memory.buffer);
    }
    return cachedFloat32ArrayMemory0;
}

let cachedFloat64ArrayMemory0 = null;
function getFloat64ArrayMemory0() {
    if (cachedFloat64ArrayMemory0 === null || cachedFloat64ArrayMemory0.byteLength === 0) {
        cachedFloat64ArrayMemory0 = new Float64Array(wasm.memory.buffer);
    }
    return cachedFloat64ArrayMemory0;
}

function getStringFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return decodeText(getUint8ArrayMemory0().subarray(ptr, ptr + len));
}

let cachedUint32ArrayMemory0 = null;
function getUint32ArrayMemory0() {
    if (cachedUint32ArrayMemory0 === null || cachedUint32ArrayMemory0.byteLength === 0) {
        cachedUint32ArrayMemory0 = new Uint32Array(wasm.memory.buffer);
    }
    return cachedUint32ArrayMemory0;
}

let cachedUint8ArrayMemory0 = null;
function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
        cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
}

function passArray8ToWasm0(arg, malloc) {
    const ptr = malloc(arg.length * 1, 1) >>> 0;
    getUint8ArrayMemory0().set(arg, ptr / 1);
    WASM_VECTOR_LEN = arg.length;
    return ptr;
}

let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
cachedTextDecoder.decode();
const MAX_SAFARI_DECODE_BYTES = 2146435072;
let numBytesDecoded = 0;
function decodeText(bytes) {
    numBytesDecoded += bytes.length;
    if (numBytesDecoded >= MAX_SAFARI_DECODE_BYTES) {
        cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
        cachedTextDecoder.decode();
        numBytesDecoded = bytes.length;
    }
    return cachedTextDecoder.decode(bytes);
}

let WASM_VECTOR_LEN = 0;

let wasmModule, wasmInstance, wasm;
function __wbg_finalize_init(instance, module) {
    wasmInstance = instance;
    wasm = instance.exports;
    wasmModule = module;
    cachedFloat32ArrayMemory0 = null;
    cachedFloat64ArrayMemory0 = null;
    cachedUint32ArrayMemory0 = null;
    cachedUint8ArrayMemory0 = null;
    wasm.__wbindgen_start();
    return wasm;
}

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (!module.ok) {
            throw new Error(`failed to fetch Wasm: ${module.status} ${module.statusText} fetching '${module.url}'`);
        }

        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);
            } catch (e) {
                const validResponse = expectedResponseType(module.type);

                if (validResponse && module.headers.get('Content-Type') !== 'application/wasm') {
                    console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                } else { throw e; }
            }
        }

        const bytes = await module.arrayBuffer();
        return await WebAssembly.instantiate(bytes, imports);
    } else {
        const instance = await WebAssembly.instantiate(module, imports);

        if (instance instanceof WebAssembly.Instance) {
            return { instance, module };
        } else {
            return instance;
        }
    }

    function expectedResponseType(type) {
        switch (type) {
            case 'basic': case 'cors': case 'default': return true;
        }
        return false;
    }
}

function initSync(module) {
    if (wasm !== undefined) return wasm;


    if (module !== undefined) {
        if (Object.getPrototypeOf(module) === Object.prototype) {
            ({module} = module)
        } else {
            console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
        }
    }

    const imports = __wbg_get_imports();
    if (!(module instanceof WebAssembly.Module)) {
        module = new WebAssembly.Module(module);
    }
    const instance = new WebAssembly.Instance(module, imports);
    return __wbg_finalize_init(instance, module);
}

let __wbg_init_promise;
async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;
    if (__wbg_init_promise === undefined) {
        __wbg_init_promise = __wbg_init_once(module_or_path);
        __wbg_init_promise.catch(() => { __wbg_init_promise = undefined; });
    }
    return __wbg_init_promise;
}

async function __wbg_init_once(module_or_path) {

    if (module_or_path !== undefined) {
        if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
            ({module_or_path} = module_or_path)
        } else {
            console.warn('using deprecated parameters for the initialization function; pass a single object instead')
        }
    }

    if (module_or_path === undefined) {
        module_or_path = new URL('binary_visualizer_wasm_bg.wasm', import.meta.url);
    }
    const imports = __wbg_get_imports();

    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }

    const { instance, module } = await __wbg_load(await module_or_path, imports);

    return __wbg_finalize_init(instance, module);
}

export { initSync, __wbg_init as default };
