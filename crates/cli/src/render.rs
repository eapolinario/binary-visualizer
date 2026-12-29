use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;

use binary_visualizer_core::{
    brightness, render_minimap_brightness, MinimapAnalysis, PairAnalysis, Scale, TripletAnalysis,
};

fn ensure_parent_dir(path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    Ok(())
}

/// Format an unsigned integer with ASCII comma thousands separators (`1234567` -> `"1,234,567"`).
pub fn format_with_commas(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len + len / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

/// Escape special HTML characters so arbitrary filenames can be safely interpolated.
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

/// Standard RFC 4648 Base64 encoder for embedding compact binary triplet buffers in HTML.
pub fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    let mut i = 0usize;
    while i + 3 <= data.len() {
        let n = ((data[i] as u32) << 16) | ((data[i + 1] as u32) << 8) | (data[i + 2] as u32);
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        out.push(TABLE[(n & 0x3F) as usize] as char);
        i += 3;
    }
    match &data[i..] {
        [b0] => {
            let n = (*b0 as u32) << 16;
            out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
            out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
            out.push('=');
            out.push('=');
        }
        [b0, b1] => {
            let n = ((*b0 as u32) << 16) | ((*b1 as u32) << 8);
            out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
            out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
            out.push('=');
        }
        _ => {}
    }
    out
}

/// Write a 256x256 grayscale ASCII P3 PPM identical in format to `visualize.py`.
pub fn write_ppm(analysis: &PairAnalysis, scale: Scale, output: &Path) -> io::Result<()> {
    ensure_parent_dir(output)?;
    let file = File::create(output)?;
    let mut writer = BufWriter::with_capacity(128 * 1024, file);

    writer.write_all(b"P3\n256 256\n255\n")?;
    let mut line = String::with_capacity(256 * 12);
    for y in 0..256usize {
        line.clear();
        let row_base = y * 256;
        for x in 0..256usize {
            if x > 0 {
                line.push(' ');
            }
            let count = analysis.grid.get(row_base + x).copied().unwrap_or(0);
            let v = brightness(count, analysis.max_count, scale);
            use std::fmt::Write as _;
            let _ = write!(line, "{v} {v} {v}");
        }
        line.push('\n');
        writer.write_all(line.as_bytes())?;
    }
    writer.flush()
}

/// Write a lightweight standalone Three.js 3D point-cloud HTML visualization
/// matching `web/index.html`'s dark aesthetic, OrbitControls, viridis palette,
/// bounding cube, axes, and summary statistics.
pub fn write_3d_html(
    analysis: &TripletAnalysis,
    scale: Scale,
    input_label: &str,
    output: &Path,
) -> io::Result<()> {
    ensure_parent_dir(output)?;
    let file = File::create(output)?;
    let mut writer = BufWriter::with_capacity(128 * 1024, file);

    // Pack [x, y, z, brightness_u8] (4 bytes per triplet) and Base64-encode.
    let mut raw = Vec::with_capacity(analysis.entries.len() * 4);
    for &(key, count) in &analysis.entries {
        let b = brightness(count, analysis.max_count, scale);
        raw.push(key[0]);
        raw.push(key[1]);
        raw.push(key[2]);
        raw.push(b);
    }
    let data_b64 = base64_encode(&raw);

    let safe_name = escape_html(input_label);
    let scale_str = scale.as_str();
    let file_size_fmt = format_with_commas(analysis.file_size);
    let unique_fmt = format_with_commas(analysis.unique_triplets);
    let shown_fmt = format_with_commas(analysis.entries.len() as u64);
    let max_fmt = format_with_commas(analysis.max_count);

    let shown_note = if (analysis.entries.len() as u64) < analysis.unique_triplets {
        format!(" (showing top {shown_fmt})")
    } else {
        String::new()
    };

    write!(
        writer,
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>3D Byte Triplet Visualization &mdash; {safe_name}</title>
<style>
  :root {{
    --bg: #0e0e0e;
    --surface: #1a1a1a;
    --border: #333;
    --text: #e0e0e0;
    --dim: #888;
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
  h1 {{ font-size: 1.35rem; font-weight: 600; margin-bottom: 0.25rem; }}
  .stats {{
    font-size: 0.85rem;
    color: var(--dim);
    margin-bottom: 1rem;
    text-align: center;
  }}
  #three-container {{
    border: 1px solid var(--border);
    border-radius: 4px;
    overflow: hidden;
    width: min(88vw, 760px);
    height: min(72vh, 760px);
  }}
  #three-container canvas {{
    display: block;
    width: 100% !important;
    height: 100% !important;
  }}
  .axis-label {{
    display: flex;
    gap: 1rem;
    font-size: 0.78rem;
    color: var(--dim);
    margin-top: 0.5rem;
    flex-wrap: wrap;
    justify-content: center;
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
<h1>3D Byte Triplet Visualization ({scale_str} scale)</h1>
<p class="stats">{safe_name} &mdash; {file_size_fmt} bytes &middot; {unique_fmt} unique triplets{shown_note} &middot; max count {max_fmt}</p>
<div id="three-container"></div>
<div class="axis-label">
  <span>X: 1st byte (0x00&ndash;0xFF)</span>
  <span>Y: 2nd byte (0x00&ndash;0xFF)</span>
  <span>Z: 3rd byte (0x00&ndash;0xFF)</span>
  <span>Color: frequency (viridis)</span>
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

  const camera = new THREE.PerspectiveCamera(
    50,
    width / height,
    1,
    2000
  );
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
    const sprite = new THREE.Sprite(
      new THREE.SpriteMaterial({{ map: new THREE.CanvasTexture(c), transparent: true }})
    );
    sprite.position.set(...position);
    sprite.scale.set(40, 15, 1);
    scene.add(sprite);
  }}
  makeLabel("X (1st)", [285, 0, 0], "#ff6666");
  makeLabel("Y (2nd)", [0, 285, 0], "#66ff66");
  makeLabel("Z (3rd)", [0, 0, 285], "#6699ff");

  function addTickLabels(axis) {{
    for (const v of [0, 128, 255]) {{
      const hex = "0x" + v.toString(16).toUpperCase().padStart(2, "0");
      const pos = axis === "x" ? [v, -18, 0] : axis === "y" ? [-18, v, 0] : [0, -18, v];
      const c = document.createElement("canvas");
      c.width = 96;
      c.height = 36;
      const ctx = c.getContext("2d");
      ctx.fillStyle = "#888";
      ctx.font = "22px monospace";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(hex, 48, 18);
      const sprite = new THREE.Sprite(
        new THREE.SpriteMaterial({{ map: new THREE.CanvasTexture(c), transparent: true }})
      );
      sprite.position.set(...pos);
      sprite.scale.set(28, 10, 1);
      scene.add(sprite);
    }}
  }}
  addTickLabels("x");
  addTickLabels("y");
  addTickLabels("z");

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

  if (DATA_B64.length > 0) {{
    const bin = atob(DATA_B64);
    const n = Math.floor(bin.length / 4);
    const positions = new Float32Array(n * 3);
    const colors = new Float32Array(n * 3);
    for (let i = 0; i < n; i++) {{
      const base = i * 4;
      positions[i * 3]     = bin.charCodeAt(base);
      positions[i * 3 + 1] = bin.charCodeAt(base + 1);
      positions[i * 3 + 2] = bin.charCodeAt(base + 2);
      const [r, g, b] = viridis(bin.charCodeAt(base + 3) / 255.0);
      colors[i * 3]     = r;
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
    const w = container.clientWidth;
    const h = container.clientHeight;
    if (w > 0 && h > 0) {{
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
      renderer.setSize(w, h);
    }}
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
"##
    )?;

    writer.flush()
}

/// Write a self-contained HTML5 Canvas interactive minimap matching `visualize.py`.
pub fn write_minimap_html(
    analysis: &MinimapAnalysis,
    scale: Scale,
    output: &Path,
) -> io::Result<()> {
    ensure_parent_dir(output)?;
    let file = File::create(output)?;
    let mut writer = BufWriter::with_capacity(128 * 1024, file);

    let bright = render_minimap_brightness(analysis, scale);
    let scale_str = scale.as_str();
    let file_size_fmt = format_with_commas(analysis.file_size);
    let num_bins = analysis.num_bins;
    let file_size = analysis.file_size;

    write!(
        writer,
        r##"<!DOCTYPE html>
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
  canvas#minimap:focus-visible {{ outline: 2px solid #6cf; outline-offset: 2px; }}
  .byte-picker {{ display: flex; align-items: center; gap: 8px; margin-bottom: 10px;
                  font-size: 12px; color: #aaa; }}
  .byte-picker select {{ background: #2a2a2a; color: #e0e0e0; border: 1px solid #444;
                         border-radius: 4px; padding: 3px 6px; font-family: monospace;
                         font-size: 12px; }}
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
<h1>Binary Minimap &mdash; {scale_str} scale</h1>
<p class="subtitle">File size: {file_size_fmt} bytes</p>
<div class="container">
  <div class="minimap-wrap">
    <span class="minimap-label">Byte value (0x00 &ndash; 0xFF)</span>
    <canvas id="minimap" width="48" height="256" tabindex="0" role="slider" aria-label="Byte frequency minimap from 0x00 to 0xFF" aria-valuemin="0" aria-valuemax="255"></canvas>
  </div>
  <div class="detail" aria-live="polite">
    <div class="byte-picker">
      <label for="byte-select">Byte value</label>
      <select id="byte-select">
        <option value="">Select a byte (0x00&ndash;0xFF)&hellip;</option>
      </select>
    </div>
    <h2 id="heading">Click a row or choose a byte value&hellip;</h2>
    <p class="info" id="info">&nbsp;</p>
    <canvas id="locbar" width="{num_bins}" height="48" role="img" aria-label="Positional distribution of the selected byte across file offsets"></canvas>
    <div class="legend"><span>Offset 0</span><span>{file_size_fmt}</span></div>
  </div>
</div>
<p class="hint">Each minimap row = one byte value. Brightness = frequency ({scale_str}).
Click a row, use the byte selector, or focus the minimap and press Arrow/Page/Home/End keys.</p>
<script>
const freq = ["##
    )?;

    for (i, &c) in analysis.freq.iter().enumerate() {
        if i > 0 {
            writer.write_all(b",")?;
        }
        write!(writer, "{c}")?;
    }
    writer.write_all(b"];\nconst bright = [")?;
    for (i, &v) in bright.iter().enumerate() {
        if i > 0 {
            writer.write_all(b",")?;
        }
        write!(writer, "{v}")?;
    }
    writer.write_all(b"];\nconst binData = {")?;

    let mut first_key = true;
    for (byte_val, byte_bins) in analysis.bins.iter().enumerate() {
        if byte_bins.is_empty() {
            continue;
        }
        if !first_key {
            writer.write_all(b",")?;
        }
        first_key = false;
        write!(writer, "\"{byte_val}\":[")?;
        for (i, &count) in byte_bins.iter().enumerate() {
            if i > 0 {
                writer.write_all(b",")?;
            }
            write!(writer, "{count}")?;
        }
        writer.write_all(b"]")?;
    }

    write!(
        writer,
        r##"}};
const numBins = {num_bins};
const fileSize = {file_size};

// --- Draw minimap strip ---
const mc = document.getElementById("minimap");
const mctx = mc.getContext("2d");
const byteSelect = document.getElementById("byte-select");
let selectedByte = null;

function drawMinimap(highlightByte) {{
  for (let b = 0; b < 256; b++) {{
    const v = bright[b];
    mctx.fillStyle = `rgb(${{v}},${{v}},${{v}})`;
    mctx.fillRect(0, b, 48, 1);
  }}
  if (highlightByte !== null) {{
    mctx.fillStyle = "#6cf";
    mctx.fillRect(0, highlightByte, 4, 1);
    mctx.fillRect(44, highlightByte, 4, 1);
  }}
}}
drawMinimap(null);

for (let b = 0; b < 256; b++) {{
  const opt = document.createElement("option");
  const hex = b.toString(16).toUpperCase().padStart(2, "0");
  opt.value = String(b);
  opt.textContent = `0x${{hex}} (${{b}}) \u2014 ${{freq[b].toLocaleString()}}`;
  byteSelect.appendChild(opt);
}}

// --- Location bar ---
const lc = document.getElementById("locbar");
const lctx = lc.getContext("2d");

function showByte(byteVal) {{
  selectedByte = byteVal;
  const hex = byteVal.toString(16).toUpperCase().padStart(2, "0");
  byteSelect.value = String(byteVal);
  mc.setAttribute("aria-valuenow", String(byteVal));
  mc.setAttribute("aria-valuetext", `Byte 0x${{hex}} (${{byteVal}}), ${{freq[byteVal].toLocaleString()}} occurrences`);
  drawMinimap(byteVal);

  document.getElementById("heading").textContent =
    "Byte 0x" + hex + " (" + byteVal + ")";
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

byteSelect.addEventListener("change", function() {{
  if (byteSelect.value !== "") {{
    showByte(parseInt(byteSelect.value, 10));
  }}
}});

mc.addEventListener("click", function(e) {{
  const rect = mc.getBoundingClientRect();
  const y = Math.floor((e.clientY - rect.top) / rect.height * 256);
  if (y >= 0 && y < 256) showByte(y);
}});

mc.addEventListener("keydown", function(e) {{
  let next = selectedByte === null ? 0 : selectedByte;
  if (e.key === "ArrowDown" || e.key === "ArrowRight") next = Math.min(255, next + 1);
  else if (e.key === "ArrowUp" || e.key === "ArrowLeft") next = Math.max(0, next - 1);
  else if (e.key === "PageDown") next = Math.min(255, next + 16);
  else if (e.key === "PageUp") next = Math.max(0, next - 16);
  else if (e.key === "Home") next = 0;
  else if (e.key === "End") next = 255;
  else return;
  e.preventDefault();
  showByte(next);
}});
</script>
</body>
</html>
"##
    )?;

    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commas_formatting() {
        assert_eq!(format_with_commas(0), "0");
        assert_eq!(format_with_commas(999), "999");
        assert_eq!(format_with_commas(1000), "1,000");
        assert_eq!(format_with_commas(1_234_567), "1,234,567");
    }

    #[test]
    fn html_escaping() {
        assert_eq!(
            escape_html(r#"<script>"a"&'b'</script>"#),
            "&lt;script&gt;&quot;a&quot;&amp;&#39;b&#39;&lt;/script&gt;"
        );
    }

    #[test]
    fn base64_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }
}
