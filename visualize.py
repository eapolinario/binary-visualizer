"""Binary file visualizer.

This module scans a binary file and renders one of three visualizations:

- ``2d``: scans consecutive byte pairs as coordinates on a 256x256 plane and
  emits a grayscale PPM heatmap.
- ``3d``: scans consecutive byte triplets and emits an interactive 3D HTML
  visualization (lightweight Three.js WebGL by default, or Plotly).
- ``minimap``: computes byte-value frequencies and binned offset distributions
  and emits an interactive HTML minimap.
"""
# /// script
# dependencies = [
#   "plotly",
#   "tqdm",
# ]
# ///

from __future__ import annotations

import argparse
import base64
import concurrent.futures
import heapq
import itertools
import json
import math
import mmap
import operator
import os
import sys
from collections import Counter, defaultdict
from pathlib import Path

from tqdm import tqdm

try:
    import plotly.colors
    import plotly.graph_objects as go

    PLOTLY_AVAILABLE = True
except ImportError:
    PLOTLY_AVAILABLE = False


DEFAULT_MINIMAP_BINS = 1024
DEFAULT_SCAN_CHUNK_SIZE = 1 << 20  # 1 MiB

GridCounts = defaultdict[tuple[int, int], int]
Grid3DCounts = defaultdict[tuple[int, int, int], int]
ByteBins = dict[int, list[int]]


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description=(
            "Visualize byte patterns in a binary file as a 2D byte-pair PPM "
            "heatmap, a 3D byte-triplet HTML plot, or an interactive HTML minimap."
        )
    )
    parser.add_argument(
        "input",
        nargs="?",
        type=Path,
        default=None,
        help="Path to the input binary file (omit when using --batch-dir)",
    )
    parser.add_argument(
        "-o",
        "--output",
        type=Path,
        default=Path("output.ppm"),
        help=(
            "Destination output path (default: output.ppm). Written directly as "
            "PPM in '2d' mode; in '3d' and 'minimap' modes the suffix is "
            "replaced with '.html'."
        ),
    )
    parser.add_argument(
        "--scale",
        choices=("linear", "sqrt", "log"),
        default="log",
        help=(
            "Tone-mapping curve for brightness. 'log' (default) highlights rare "
            "values, 'sqrt' is softer, and 'linear' matches the raw counts."
        ),
    )
    parser.add_argument(
        "--mode",
        choices=("2d", "3d", "minimap"),
        default="2d",
        help=(
            "Visualization mode. '2d' (default) scans byte pairs for a single "
            "256x256 PPM heatmap. '3d' scans byte triplets and outputs an "
            "interactive 3D HTML visualization. 'minimap' shows byte value "
            "frequency as a 256-row strip; click a row to see where that byte "
            "value appears in the file."
        ),
    )
    parser.add_argument(
        "--renderer",
        choices=("threejs", "plotly"),
        default="threejs",
        help=(
            "3D HTML renderer when --mode is '3d'. 'threejs' (default) emits "
            "a lightweight standalone Three.js WebGL page; 'plotly' emits a "
            "Plotly scatter plot."
        ),
    )
    parser.add_argument(
        "--batch-dir",
        type=Path,
        default=None,
        help="Process all readable regular files in this directory in a single run",
    )
    parser.add_argument(
        "--output-dir",
        type=Path,
        default=None,
        help="Destination directory for outputs when using --batch-dir",
    )
    parser.add_argument(
        "--jobs",
        type=int,
        default=1,
        help=(
            "Worker processes for --batch-dir. Use 1 for sequential execution "
            "(default), >1 for a fixed worker pool, or 0 to use all CPU cores."
        ),
    )

    args = parser.parse_args(argv)

    if args.input is not None and args.batch_dir is not None:
        parser.error("Provide either an input file or --batch-dir, not both.")
    if args.input is None and args.batch_dir is None:
        parser.error("Provide either an input file or --batch-dir.")
    if args.batch_dir is not None and args.output_dir is None:
        parser.error("--output-dir is required when using --batch-dir.")
    if args.output_dir is not None and args.batch_dir is None:
        parser.error("--output-dir can only be used with --batch-dir.")
    if args.jobs < 0:
        parser.error("--jobs must be >= 0.")

    return args


def scan_pairs(
    path: Path,
    *,
    chunk_size: int = DEFAULT_SCAN_CHUNK_SIZE,
    show_progress: bool = True,
) -> GridCounts:
    """Return a grid of pair frequencies keyed by ``(x, y)`` tuples.

    Streams memory-mapped chunks into a fixed 65,536-entry histogram using
    16-bit views for even and odd offsets, keeping memory bounded regardless of
    file size and preserving exact 1-byte chunk boundary overlap.
    """

    if chunk_size < 1:
        raise ValueError("chunk_size must be >= 1")

    counts: GridCounts = defaultdict(int)
    file_size = path.stat().st_size
    if file_size < 2:
        return counts

    flat = [0] * 65536
    total_pairs = file_size - 1

    with (
        path.open("rb") as handle,
        mmap.mmap(handle.fileno(), 0, access=mmap.ACCESS_READ) as mm,
        memoryview(mm) as mv,
        tqdm(
            total=total_pairs,
            desc="Scanning byte pairs",
            unit="pairs",
            disable=not show_progress,
        ) as pbar,
    ):
        for start in range(0, total_pairs, chunk_size):
            end = min(start + chunk_size + 1, file_size)
            with mv[start:end] as chunk:
                n = len(chunk)
                even_len = n & ~1
                if even_len:
                    with (
                        chunk[:even_len] as even_slice,
                        even_slice.cast("H") as even_u16,
                    ):
                        for key, count in Counter(even_u16).items():
                            flat[key] += count
                odd_len = (n - 1) & ~1
                if odd_len:
                    with (
                        chunk[1 : 1 + odd_len] as odd_slice,
                        odd_slice.cast("H") as odd_u16,
                    ):
                        for key, count in Counter(odd_u16).items():
                            flat[key] += count
            pbar.update(end - start - 1)

    if sys.byteorder == "little":
        for key, count in enumerate(flat):
            if count:
                counts[(key & 0xFF, key >> 8)] = count
    else:
        for key, count in enumerate(flat):
            if count:
                counts[(key >> 8, key & 0xFF)] = count

    return counts


def scan_triplets(
    path: Path,
    *,
    chunk_size: int = DEFAULT_SCAN_CHUNK_SIZE,
    show_progress: bool = True,
) -> Grid3DCounts:
    """Return a 3D grid of triplet frequencies keyed by ``(x, y, z)`` tuples.

    Counts triplets using compact 24-bit integer-packed keys over memory-mapped
    chunks (with 2-byte boundary overlap) and unpacks only unique non-zero keys
    into 3-tuples at the end.
    """

    if chunk_size < 1:
        raise ValueError("chunk_size must be >= 1")

    counts: Grid3DCounts = defaultdict(int)
    file_size = path.stat().st_size
    if file_size < 3:
        return counts

    packed: Counter[int] = Counter()
    total_triplets = file_size - 2
    little = sys.byteorder == "little"
    and_ = operator.and_
    rshift = operator.rshift
    repeat = itertools.repeat

    with (
        path.open("rb") as handle,
        mmap.mmap(handle.fileno(), 0, access=mmap.ACCESS_READ) as mm,
        memoryview(mm) as mv,
        tqdm(
            total=total_triplets,
            desc="Scanning byte triplets",
            unit="triplets",
            disable=not show_progress,
        ) as pbar,
    ):
        for start in range(0, total_triplets, chunk_size):
            end = min(start + chunk_size + 2, file_size)
            with mv[start:end] as chunk:
                n = len(chunk)
                for off in range(4):
                    aligned = (n - off) & ~3
                    if aligned > 0:
                        with (
                            chunk[off : off + aligned] as u32_slice,
                            u32_slice.cast("I") as u32s,
                        ):
                            if little:
                                packed.update(map(and_, u32s, repeat(0xFFFFFF)))
                            else:
                                packed.update(map(rshift, u32s, repeat(8)))
                # The final triplet at index n - 3 has no 4th byte to form a u32.
                last = n - 3
                if little:
                    last_key = (
                        chunk[last]
                        | (chunk[last + 1] << 8)
                        | (chunk[last + 2] << 16)
                    )
                else:
                    last_key = (
                        (chunk[last] << 16)
                        | (chunk[last + 1] << 8)
                        | chunk[last + 2]
                    )
                packed[last_key] += 1
            pbar.update(end - start - 2)

    if little:
        for key, count in packed.items():
            counts[(key & 0xFF, (key >> 8) & 0xFF, key >> 16)] = count
    else:
        for key, count in packed.items():
            counts[(key >> 16, (key >> 8) & 0xFF, key & 0xFF)] = count

    return counts


def scan_byte_bins(
    path: Path,
    num_bins: int = DEFAULT_MINIMAP_BINS,
    *,
    show_progress: bool = True,
) -> tuple[ByteBins, list[int], int]:
    """Return binned byte counts, per-byte totals, and total file size.

    Scans the file directly into ``num_bins`` positional buckets per byte value
    using integer bin boundaries equivalent to ``offset * num_bins // file_size``,
    keeping memory usage bounded at ``O(256 * num_bins)`` regardless of file size.
    """

    if num_bins < 1:
        raise ValueError("num_bins must be >= 1")

    bin_data: ByteBins = {}
    freq = [0] * 256

    file_size = path.stat().st_size
    if file_size == 0:
        return bin_data, freq, 0

    with (
        path.open("rb") as handle,
        mmap.mmap(handle.fileno(), 0, access=mmap.ACCESS_READ) as mm,
        memoryview(mm) as mv,
        tqdm(
            total=file_size,
            desc="Scanning byte bins",
            unit="bytes",
            disable=not show_progress,
        ) as pbar,
    ):
        for idx in range(num_bins):
            start = (idx * file_size + num_bins - 1) // num_bins
            end = ((idx + 1) * file_size + num_bins - 1) // num_bins
            if start >= end:
                continue
            with mv[start:end] as chunk:
                counts = Counter(chunk)
            for byte_val, count in counts.items():
                freq[byte_val] += count
                bins = bin_data.get(byte_val)
                if bins is None:
                    bins = [0] * num_bins
                    bin_data[byte_val] = bins
                bins[idx] = count
            pbar.update(end - start)

    return bin_data, freq, file_size


def max_count(counts: GridCounts) -> int:
    """Return the maximum frequency present in the grid."""

    return max(counts.values(), default=0)


def max_count_3d(counts: Grid3DCounts) -> int:
    """Return the maximum frequency present in the 3D grid."""

    return max(counts.values(), default=0)


def brightness(value: int, max_value: int, mode: str) -> int:
    """Convert a count to a grayscale value (0-255) using the requested curve."""

    if value == 0 or max_value == 0:
        return 0

    ratio = value / max_value
    if mode == "log":
        ratio = math.log1p(value) / math.log1p(max_value)
    elif mode == "sqrt":
        ratio = math.sqrt(ratio)

    ratio = max(0.0, min(1.0, ratio))
    scaled = ratio * 255
    # ``max`` ensures the faintest non-zero pair is not pure black.
    return min(255, max(1, round(scaled)))


def write_ppm(
    counts: GridCounts,
    peak: int,
    output: Path,
    scale: str,
    *,
    show_progress: bool = True,
) -> None:
    """Write the grayscale visualization as an ASCII PPM file."""

    output.parent.mkdir(parents=True, exist_ok=True)
    with output.open("w", encoding="ascii") as handle:
        handle.write("P3\n256 256\n255\n")
        for y in tqdm(
            range(256),
            desc="Writing PPM",
            unit="rows",
            disable=not show_progress,
        ):
            row_values = []
            for x in range(256):
                count = counts.get((x, y), 0)
                value = brightness(count, peak, scale)
                row_values.append(f"{value} {value} {value}")
            handle.write(" ".join(row_values) + "\n")


def write_threejs_3d(
    counts: Grid3DCounts,
    peak: int,
    output: Path,
    scale: str,
    max_points: int = 100000,
) -> None:
    """Write a lightweight standalone 3D Three.js WebGL visualization as HTML.

    Encodes each triplet as four bytes ``(x, y, z, brightness)`` in a compact
    base64 payload and renders it with Three.js OrbitControls, a viridis
    colormap, bounding cube wireframe, colored axes, and summary stats without
    requiring Plotly.
    """

    triplets = [(coords, count) for coords, count in counts.items() if count > 0]
    total_triplets = len(triplets)

    if max_points > 0 and total_triplets > max_points:
        print(f"Sampling {max_points:,} of {total_triplets:,} triplets for performance")
        triplets = heapq.nlargest(max_points, triplets, key=lambda item: item[1])

    displayed_points = len(triplets)
    buf = bytearray(displayed_points * 4)
    offset = 0
    for (x, y, z), count in triplets:
        buf[offset] = x
        buf[offset + 1] = y
        buf[offset + 2] = z
        buf[offset + 3] = brightness(count, peak, scale)
        offset += 4

    data_b64 = base64.b64encode(buf).decode("ascii")

    if displayed_points < total_triplets:
        triplet_summary = (
            f"{displayed_points:,} of {total_triplets:,} unique triplets"
        )
    else:
        triplet_summary = f"{total_triplets:,} unique triplets"

    html_path = output.with_suffix(".html")
    html_path.parent.mkdir(parents=True, exist_ok=True)

    with html_path.open("w", encoding="utf-8") as handle:
        handle.write(f"""\
<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>3D Byte Triplet Visualization ({scale} scale)</title>
<style>
  :root {{
    --bg: #0e0e0e;
    --surface: #1a1a1a;
    --border: #333;
    --text: #e0e0e0;
    --dim: #888;
    --accent: #6cf;
  }}
  *, *::before, *::after {{ box-sizing: border-box; margin: 0; padding: 0; }}
  body {{
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
    background: var(--bg);
    color: var(--text);
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 1.5rem 1rem;
  }}
  h1 {{
    font-size: 1.35rem;
    font-weight: 600;
    margin-bottom: 0.25rem;
  }}
  #stats {{
    font-size: 0.85rem;
    color: var(--dim);
    margin-bottom: 1rem;
    text-align: center;
  }}
  #three-wrap {{
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 100%;
  }}
  #three-container {{
    border: 1px solid var(--border);
    border-radius: 4px;
    overflow: hidden;
    width: min(800px, 92vw);
    height: min(760px, 76vh);
    background: var(--surface);
  }}
  #three-container canvas {{
    display: block;
    width: 100% !important;
    height: 100% !important;
  }}
  .axis-label {{
    display: flex;
    gap: 1rem;
    flex-wrap: wrap;
    justify-content: center;
    font-size: 0.78rem;
    color: var(--dim);
    margin-top: 0.6rem;
  }}
  .hint {{
    margin-top: 0.4rem;
    font-size: 0.75rem;
    color: #666;
  }}
</style>
<script type="importmap">
{{
  "imports": {{
    "three": "https://cdn.jsdelivr.net/npm/three@0.162.0/build/three.module.js",
    "three/addons/": "https://cdn.jsdelivr.net/npm/three@0.162.0/examples/jsm/"
  }}
}}
</script>
</head>
<body>
<h1>3D Byte Triplet Visualization ({scale} scale)</h1>
<div id="stats">{triplet_summary} &middot; max count {peak:,} &middot; {scale} scale</div>
<div id="three-wrap">
  <div id="three-container"></div>
  <span class="axis-label">
    <span>X: 1st byte</span>
    <span>Y: 2nd byte</span>
    <span>Z: 3rd byte</span>
    <span>Color: frequency (viridis)</span>
  </span>
  <span class="hint">Drag to rotate &middot; Scroll to zoom &middot; Right-drag to pan</span>
</div>
<script type="module">
  import * as THREE from "three";
  import {{ OrbitControls }} from "three/addons/controls/OrbitControls.js";

  const DATA_B64 = "{data_b64}";
  const container = document.getElementById("three-container");

  const scene = new THREE.Scene();
  scene.background = new THREE.Color(0x0e0e0e);

  const width = container.clientWidth || 700;
  const height = container.clientHeight || 700;

  const camera = new THREE.PerspectiveCamera(50, width / height, 1, 2000);
  camera.position.set(420, 320, 420);

  const renderer = new THREE.WebGLRenderer({{ antialias: true }});
  renderer.setPixelRatio(window.devicePixelRatio);
  renderer.setSize(width, height);
  container.appendChild(renderer.domElement);

  const controls = new OrbitControls(camera, renderer.domElement);
  controls.target.set(128, 128, 128);
  controls.enableDamping = true;
  controls.dampingFactor = 0.08;
  controls.autoRotate = true;
  controls.autoRotateSpeed = 1.2;
  controls.update();
  controls.addEventListener("start", () => {{ controls.autoRotate = false; }});

  // Bounding cube wireframe
  const boxGeo = new THREE.BoxGeometry(256, 256, 256);
  const edges = new THREE.EdgesGeometry(boxGeo);
  const cube = new THREE.LineSegments(edges, new THREE.LineBasicMaterial({{ color: 0x444444 }}));
  cube.position.set(128, 128, 128);
  scene.add(cube);

  // Colored axis lines
  function addAxis(from, to, color) {{
    const geo = new THREE.BufferGeometry().setFromPoints([
      new THREE.Vector3(...from),
      new THREE.Vector3(...to),
    ]);
    scene.add(new THREE.Line(geo, new THREE.LineBasicMaterial({{ color }})));
  }}
  addAxis([0, 0, 0], [270, 0, 0], 0xff4444);
  addAxis([0, 0, 0], [0, 270, 0], 0x44ff44);
  addAxis([0, 0, 0], [0, 0, 270], 0x4488ff);

  // Sprite axis labels
  function makeLabel(text, position, color) {{
    const c = document.createElement("canvas");
    c.width = 128;
    c.height = 48;
    const ctx = c.getContext("2d");
    ctx.fillStyle = color;
    ctx.font = "bold 28px sans-serif";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(text, 64, 24);
    const tex = new THREE.CanvasTexture(c);
    const sprite = new THREE.Sprite(new THREE.SpriteMaterial({{ map: tex, transparent: true }}));
    sprite.position.set(...position);
    sprite.scale.set(40, 15, 1);
    scene.add(sprite);
  }}
  makeLabel("X (1st)", [285, 0, 0], "#ff6666");
  makeLabel("Y (2nd)", [0, 285, 0], "#66ff66");
  makeLabel("Z (3rd)", [0, 0, 285], "#6699ff");

  // Tick labels at 0x00, 0x80, 0xFF
  function addTickLabels(axis) {{
    for (const v of [0, 128, 255]) {{
      const hex = "0x" + v.toString(16).toUpperCase().padStart(2, "0");
      let pos;
      if (axis === "x") pos = [v, -18, 0];
      else if (axis === "y") pos = [-18, v, 0];
      else pos = [0, -18, v];
      const c = document.createElement("canvas");
      c.width = 96;
      c.height = 36;
      const ctx = c.getContext("2d");
      ctx.fillStyle = "#888";
      ctx.font = "22px monospace";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(hex, 48, 18);
      const tex = new THREE.CanvasTexture(c);
      const sprite = new THREE.Sprite(new THREE.SpriteMaterial({{ map: tex, transparent: true }}));
      sprite.position.set(...pos);
      sprite.scale.set(28, 10, 1);
      scene.add(sprite);
    }}
  }}
  addTickLabels("x");
  addTickLabels("y");
  addTickLabels("z");

  // Viridis colormap
  function viridis(t) {{
    t = Math.max(0, Math.min(1, t));
    const C = [
      [0.267, 0.004, 0.329],
      [0.282, 0.141, 0.458],
      [0.127, 0.567, 0.551],
      [0.544, 0.774, 0.247],
      [0.993, 0.906, 0.144],
    ];
    const idx = t * (C.length - 1);
    const i = Math.min(Math.floor(idx), C.length - 2);
    const f = idx - i;
    return [
      C[i][0] + f * (C[i + 1][0] - C[i][0]),
      C[i][1] + f * (C[i + 1][1] - C[i][1]),
      C[i][2] + f * (C[i + 1][2] - C[i][2]),
    ];
  }}

  // Decode base64 packed [x, y, z, brightness] bytes
  if (DATA_B64.length > 0) {{
    const raw = atob(DATA_B64);
    const n = raw.length / 4;
    const positions = new Float32Array(n * 3);
    const colors = new Float32Array(n * 3);
    for (let i = 0; i < n; i++) {{
      const base = i * 4;
      positions[i * 3] = raw.charCodeAt(base);
      positions[i * 3 + 1] = raw.charCodeAt(base + 1);
      positions[i * 3 + 2] = raw.charCodeAt(base + 2);
      const [r, g, b] = viridis(raw.charCodeAt(base + 3) / 255);
      colors[i * 3] = r;
      colors[i * 3 + 1] = g;
      colors[i * 3 + 2] = b;
    }}
    const geo = new THREE.BufferGeometry();
    geo.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    geo.setAttribute("color", new THREE.BufferAttribute(colors, 3));
    const mat = new THREE.PointsMaterial({{
      size: 1.8,
      vertexColors: true,
      sizeAttenuation: true,
      transparent: true,
      opacity: 0.85,
      depthWrite: false,
    }});
    scene.add(new THREE.Points(geo, mat));
  }}

  window.addEventListener("resize", () => {{
    const w = container.clientWidth || 700;
    const h = container.clientHeight || 700;
    camera.aspect = w / h;
    camera.updateProjectionMatrix();
    renderer.setSize(w, h);
  }});

  function animate() {{
    requestAnimationFrame(animate);
    controls.update();
    renderer.render(scene, camera);
  }}
  animate();
</script>
</body>
</html>
""")

    print(f"Wrote interactive 3D visualization to {html_path}")
    print(f"Total unique triplets: {displayed_points:,}")


def write_plotly_3d(
    counts: Grid3DCounts,
    peak: int,
    output: Path,
    scale: str,
    max_points: int = 100000,
    *,
    show_progress: bool = True,
) -> None:
    """Write an interactive 3D Plotly visualization as HTML.

    Creates a 3D scatter plot where each point represents a byte triplet.
    Point size and color represent frequency (applying the selected tone mapping).
    Only non-zero triplets are displayed to keep the visualization manageable.

    If there are more than max_points triplets, intelligently sample them,
    prioritizing high-frequency triplets for better performance and visual quality.
    """

    if not PLOTLY_AVAILABLE:
        raise ImportError(
            "Plotly is required for 3D visualization. "
            "Run this script with 'uv run' to automatically install dependencies."
        )

    # Extract non-zero triplets
    triplets = [(coords, count) for coords, count in counts.items() if count > 0]
    total_triplets = len(triplets)

    # Sample if needed to keep browser performance reasonable
    if total_triplets > max_points:
        print(f"Sampling {max_points:,} of {total_triplets:,} triplets for performance")
        # Sort by frequency (descending) to keep most significant patterns
        print("Sorting triplets by frequency...")
        triplets = heapq.nlargest(max_points, triplets, key=lambda item: item[1])

    x_coords = []
    y_coords = []
    z_coords = []
    rgba_colors = []
    values = []  # Keep values for colorbar reference
    hover_text = []

    # Get the viridis colorscale
    viridis = plotly.colors.sequential.Viridis

    for (x, y, z), count in tqdm(
        triplets,
        desc="Processing triplets",
        unit="triplets",
        disable=not show_progress,
    ):
        x_coords.append(x)
        y_coords.append(y)
        z_coords.append(z)
        # Apply tone mapping to the count
        mapped_value = brightness(count, peak, scale)
        values.append(mapped_value)
        # Calculate opacity based on frequency (0.2 to 1.0 range)
        # More common points are more opaque
        opacity = 0.2 + (mapped_value / 255) * 0.8

        # Map the value to a viridis color and add alpha channel
        # Normalize mapped_value to 0-1 range for colorscale lookup
        norm_value = mapped_value / 255
        # Get color from viridis scale
        color_idx = int(norm_value * (len(viridis) - 1))
        rgb_str = viridis[color_idx]
        # Convert hex to RGB
        rgb = plotly.colors.hex_to_rgb(rgb_str)
        # Create RGBA string with variable alpha
        rgba = f"rgba({rgb[0]}, {rgb[1]}, {rgb[2]}, {opacity})"
        rgba_colors.append(rgba)

        hover_text.append(
            f"Triplet: [{x:02x}, {y:02x}, {z:02x}]<br>"
            f"Count: {count}<br>"
            f"Brightness: {mapped_value}/255<br>"
            f"Opacity: {opacity:.2f}"
        )

    # Create 3D scatter plot with RGBA colors for variable transparency
    main_trace = go.Scatter3d(
        x=x_coords,
        y=y_coords,
        z=z_coords,
        mode="markers",
        marker={
            "size": 3,
            "color": rgba_colors,
        },
        text=hover_text,
        hoverinfo="text",
        name="Triplets",
    )

    # Add invisible trace for colorbar legend
    # This shows the frequency scale without the transparency
    colorbar_trace = go.Scatter3d(
        x=[None],  # No actual points
        y=[None],
        z=[None],
        mode="markers",
        marker={
            "size": 3,
            "color": [0, 255],  # Min and max values
            "colorscale": "Viridis",
            "showscale": True,
            "colorbar": {
                "title": "Frequency<br>(mapped)",
                "tickvals": [0, 64, 128, 192, 255],
                "ticktext": ["Low", "", "Medium", "", "High"],
            },
            "cmin": 0,
            "cmax": 255,
        },
        showlegend=False,
        hoverinfo="skip",
    )

    fig = go.Figure(data=[main_trace, colorbar_trace])

    fig.update_layout(
        title=f"3D Byte Triplet Visualization ({scale} scale)",
        scene={
            "xaxis_title": "Byte 1 (0x00-0xFF)",
            "yaxis_title": "Byte 2 (0x00-0xFF)",
            "zaxis_title": "Byte 3 (0x00-0xFF)",
            "xaxis": {"range": [0, 255]},
            "yaxis": {"range": [0, 255]},
            "zaxis": {"range": [0, 255]},
        },
        width=1200,
        height=900,
    )

    output_dir = output.parent
    output_dir.mkdir(parents=True, exist_ok=True)

    # Change extension to .html
    html_path = output.with_suffix(".html")
    fig.write_html(str(html_path))

    print(f"Wrote interactive 3D visualization to {html_path}")
    print(f"Total unique triplets: {len(x_coords):,}")


def write_minimap_html(
    bin_data: ByteBins,
    freq: list[int],
    file_size: int,
    output: Path,
    scale: str,
    num_bins: int = DEFAULT_MINIMAP_BINS,
) -> None:
    """Write an interactive byte-value minimap as a self-contained HTML file.

    The minimap is a 256-row strip where each row represents a byte value
    (0x00-0xFF). Row brightness reflects how frequently that byte appears.
    Clicking a row reveals a location bar showing where that byte value
    occurs throughout the file.
    """

    if num_bins < 1:
        raise ValueError("num_bins must be >= 1")
    if len(freq) != 256:
        raise ValueError("freq must have exactly 256 entries")

    peak_freq = max(freq) if freq else 0

    # Brightness values for each byte (used by the minimap strip)
    bright = [brightness(f, peak_freq, scale) for f in freq]

    html_path = output.with_suffix(".html")
    html_path.parent.mkdir(parents=True, exist_ok=True)

    with html_path.open("w", encoding="utf-8") as f:
        f.write(f"""\
<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Binary Minimap</title>
<style>
  * {{ margin: 0; padding: 0; box-sizing: border-box; }}
  body {{ background: #1e1e1e; color: #ccc; font-family: monospace;
         display: flex; flex-direction: column; align-items: center;
         padding: 20px; }}
  h1 {{ margin-bottom: 8px; font-size: 18px; }}
  .subtitle {{ margin-bottom: 16px; font-size: 12px; color: #888; }}
  .container {{ display: flex; gap: 24px; align-items: flex-start; }}
  .minimap-wrap {{ display: flex; flex-direction: column; align-items: center; }}
  .minimap-label {{ font-size: 11px; color: #888; margin-bottom: 4px; }}
  canvas#minimap {{ cursor: pointer; border: 1px solid #444;
                    image-rendering: pixelated; }}
  .detail {{ width: 600px; }}
  .detail h2 {{ font-size: 14px; margin-bottom: 8px; }}
  .info {{ font-size: 12px; margin-bottom: 8px; color: #aaa; }}
  canvas#locbar {{ border: 1px solid #444; width: 100%; height: 48px; }}
  .legend {{ display: flex; justify-content: space-between; font-size: 10px;
             color: #666; margin-top: 2px; }}
  .hint {{ margin-top: 24px; font-size: 11px; color: #666; }}
</style>
</head>
<body>
<h1>Binary Minimap &mdash; {scale} scale</h1>
<p class="subtitle">File size: {file_size:,} bytes</p>
<div class="container">
  <div class="minimap-wrap">
    <span class="minimap-label">Byte value (0x00 &ndash; 0xFF)</span>
    <canvas id="minimap" width="48" height="256"></canvas>
  </div>
  <div class="detail">
    <h2 id="heading">Click a row in the minimap&hellip;</h2>
    <p class="info" id="info">&nbsp;</p>
    <canvas id="locbar" width="{num_bins}" height="48"></canvas>
    <div class="legend"><span>Offset 0</span><span>{file_size:,}</span></div>
  </div>
</div>
<p class="hint">Each minimap row = one byte value. Brightness = frequency ({scale}).
Click to see where that byte appears in the file.</p>
<script>
const freq = {json.dumps(freq)};
const bright = {json.dumps(bright)};
const binData = {json.dumps(bin_data)};
const numBins = {num_bins};
const fileSize = {file_size};

// --- Draw minimap strip ---
const mc = document.getElementById("minimap");
const mctx = mc.getContext("2d");
for (let b = 0; b < 256; b++) {{
  const v = bright[b];
  mctx.fillStyle = `rgb(${{v}},${{v}},${{v}})`;
  mctx.fillRect(0, b, 48, 1);
}}

// --- Location bar ---
const lc = document.getElementById("locbar");
const lctx = lc.getContext("2d");

function showByte(byteVal) {{
  document.getElementById("heading").textContent =
    "Byte 0x" + byteVal.toString(16).toUpperCase().padStart(2, "0") +
    " (" + byteVal + ")";
  document.getElementById("info").textContent =
    "Frequency: " + freq[byteVal].toLocaleString() + " occurrences";

  lctx.fillStyle = "#111";
  lctx.fillRect(0, 0, lc.width, lc.height);

  const bins = binData[byteVal.toString()];
  if (!bins) return;

  let maxBin = 0;
  for (let i = 0; i < bins.length; i++) {{
    if (bins[i] > maxBin) maxBin = bins[i];
  }}
  if (maxBin === 0) return;

  for (let i = 0; i < numBins; i++) {{
    if (bins[i] === 0) continue;
    const ratio = bins[i] / maxBin;
    const h = Math.max(1, Math.round(ratio * lc.height));
    const g = Math.round(50 + ratio * 205);
    lctx.fillStyle = `rgb(0,${{g}},0)`;
    lctx.fillRect(i, lc.height - h, 1, h);
  }}
}}

mc.addEventListener("click", function(e) {{
  const rect = mc.getBoundingClientRect();
  const y = Math.floor((e.clientY - rect.top) / rect.height * 256);
  if (y >= 0 && y < 256) showByte(y);
}});
</script>
</body>
</html>
""")

    print(f"Wrote interactive minimap to {html_path}")


def iter_batch_files(batch_dir: Path) -> list[Path]:
    """Return all readable regular files directly inside ``batch_dir``."""

    if not batch_dir.is_dir():
        raise FileNotFoundError(f"Batch directory does not exist: {batch_dir}")

    files: list[Path] = []
    for entry in sorted(batch_dir.iterdir(), key=lambda p: p.name):
        try:
            if entry.is_file() and os.access(entry, os.R_OK):
                files.append(entry)
        except OSError:
            continue
    return files


def batch_output_path(output_dir: Path, input_path: Path, mode: str) -> Path:
    """Compute the destination file path for one file in batch mode."""

    suffix = ".ppm" if mode == "2d" else ".html"
    return output_dir / f"{input_path.name}{suffix}"


def process_file(
    input_path: Path,
    output_path: Path,
    mode: str,
    scale: str,
    renderer: str = "threejs",
    *,
    show_progress: bool = True,
) -> Path:
    """Process a single input file and return the written output path."""

    if mode == "2d":
        counts = scan_pairs(input_path, show_progress=show_progress)
        peak = max_count(counts)
        write_ppm(counts, peak, output_path, scale, show_progress=show_progress)
        return output_path

    if mode == "3d":
        counts_3d = scan_triplets(input_path, show_progress=show_progress)
        peak = max_count_3d(counts_3d)
        if renderer == "plotly":
            write_plotly_3d(
                counts_3d,
                peak,
                output_path,
                scale,
                show_progress=show_progress,
            )
        else:
            write_threejs_3d(counts_3d, peak, output_path, scale)
        return output_path.with_suffix(".html")

    # minimap mode
    bin_data, freq, file_size = scan_byte_bins(
        input_path, show_progress=show_progress
    )
    write_minimap_html(bin_data, freq, file_size, output_path, scale)
    return output_path.with_suffix(".html")


def _batch_worker(task: tuple[Path, Path, str, str, str]) -> Path:
    input_path, output_path, mode, scale, renderer = task
    return process_file(
        input_path,
        output_path,
        mode=mode,
        scale=scale,
        renderer=renderer,
        show_progress=False,
    )


def run_batch(
    batch_dir: Path,
    output_dir: Path,
    mode: str,
    scale: str,
    renderer: str = "threejs",
    jobs: int = 1,
) -> list[Path]:
    """Process all readable regular files in ``batch_dir`` into ``output_dir``."""

    if jobs < 0:
        raise ValueError("jobs must be >= 0")

    output_dir.mkdir(parents=True, exist_ok=True)
    files = iter_batch_files(batch_dir)
    if not files:
        return []

    tasks = [
        (
            input_path,
            batch_output_path(output_dir, input_path, mode),
            mode,
            scale,
            renderer,
        )
        for input_path in files
    ]

    worker_count = (os.cpu_count() or 1) if jobs == 0 else jobs
    if worker_count > 1 and len(tasks) > 1:
        with concurrent.futures.ProcessPoolExecutor(
            max_workers=worker_count
        ) as executor:
            return list(
                tqdm(
                    executor.map(_batch_worker, tasks),
                    total=len(tasks),
                    desc="Processing files",
                    unit="files",
                )
            )

    return [
        _batch_worker(task)
        for task in tqdm(tasks, desc="Processing files", unit="files")
    ]


def main() -> None:
    args = parse_args()

    if args.batch_dir is not None:
        run_batch(
            batch_dir=args.batch_dir,
            output_dir=args.output_dir,
            mode=args.mode,
            scale=args.scale,
            renderer=args.renderer,
            jobs=args.jobs,
        )
    else:
        process_file(
            input_path=args.input,
            output_path=args.output,
            mode=args.mode,
            scale=args.scale,
            renderer=args.renderer,
        )


if __name__ == "__main__":
    main()
