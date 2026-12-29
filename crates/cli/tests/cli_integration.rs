use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("bv-cli-test-{}-{}-{id}", std::process::id(), label));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        Self { path: dir }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn cli_cmd() -> Command {
    Command::new(env!("CARGO_BIN_EXE_binary-visualizer"))
}

#[test]
fn mode_2d_ppm_exact_format_and_pixels() {
    let tmp = TempDir::new("2d");
    let input = tmp.path().join("sample.bin");
    // Pairs: (0,1) x2, (1,0) x2, (0,2) x1 -> peak = 2
    fs::write(&input, [0u8, 1, 0, 1, 0, 2]).unwrap();
    let output = tmp.path().join("out.ppm");

    let status = cli_cmd()
        .args([
            input.to_str().unwrap(),
            "--mode",
            "2d",
            "--scale",
            "linear",
            "-o",
            output.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let content = fs::read_to_string(&output).unwrap();
    let mut lines = content.lines();
    assert_eq!(lines.next(), Some("P3"));
    assert_eq!(lines.next(), Some("256 256"));
    assert_eq!(lines.next(), Some("255"));

    let rows: Vec<&str> = lines.collect();
    assert_eq!(rows.len(), 256);

    // Row y=1, x=0 => pair (0,1) count=2 => 255 255 255
    let row1_nums: Vec<u8> = rows[1]
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .collect();
    assert_eq!(row1_nums.len(), 256 * 3);
    assert_eq!(&row1_nums[0..3], &[255, 255, 255]);
    assert_eq!(&row1_nums[3..6], &[0, 0, 0]);

    // Row y=2, x=0 => pair (0,2) count=1 => round(0.5 * 255) = 128
    let row2_nums: Vec<u8> = rows[2]
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .collect();
    assert_eq!(&row2_nums[0..3], &[128, 128, 128]);
}

#[test]
fn mode_3d_lightweight_threejs_html() {
    let tmp = TempDir::new("3d");
    let input = tmp.path().join("sample.bin");
    let data: Vec<u8> = (0..1000).map(|i| ((i * 29 + 7) % 256) as u8).collect();
    fs::write(&input, &data).unwrap();
    let output_ppm = tmp.path().join("vis_3d.ppm");
    let expected_html = tmp.path().join("vis_3d.html");

    let status = cli_cmd()
        .args([
            input.to_str().unwrap(),
            "--mode",
            "3d",
            "--scale",
            "log",
            "--max-points",
            "100",
            "-o",
            output_ppm.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert!(!output_ppm.exists());
    assert!(expected_html.exists());

    let html = fs::read_to_string(&expected_html).unwrap();
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("OrbitControls"));
    assert!(html.contains("three@0.162.0"));
    assert!(html.contains("viridis"));
    assert!(html.contains("BoxGeometry(256, 256, 256)"));
    assert!(html.contains("3D Byte Triplet Visualization (log scale)"));
    assert!(html.contains("1,000 bytes"));
    assert!(html.contains("showing top 100"));
    // Verify it is orders of magnitude smaller than 20 MB Plotly HTML
    assert!(
        html.len() < 32 * 1024,
        "3D HTML unexpectedly large: {} bytes",
        html.len()
    );
}

#[test]
fn mode_minimap_interactive_html() {
    let tmp = TempDir::new("minimap");
    let input = tmp.path().join("sample.bin");
    fs::write(&input, [10u8, 20, 30, 10, 20, 10]).unwrap();
    let output_ppm = tmp.path().join("minimap.ppm");
    let expected_html = tmp.path().join("minimap.html");

    let status = cli_cmd()
        .args([
            input.to_str().unwrap(),
            "--mode",
            "minimap",
            "--scale",
            "sqrt",
            "--bins",
            "64",
            "-o",
            output_ppm.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert!(expected_html.exists());

    let html = fs::read_to_string(&expected_html).unwrap();
    assert!(html.contains("Binary Minimap &mdash; sqrt scale"));
    assert!(html.contains("File size: 6 bytes"));
    assert!(html.contains(r#"<canvas id="minimap" width="48" height="256""#));
    assert!(html.contains(r#"<canvas id="locbar" width="64" height="48""#));
    assert!(html.contains("const numBins = 64;"));
    assert!(html.contains("const fileSize = 6;"));
    assert!(html.contains(r#""10":"#));
    assert!(html.contains(r#""20":"#));
    assert!(html.contains(r#""30":"#));
    // Byte 0 never appeared, so it must not be present in binData
    assert!(!html.contains(r#""0":"#));
}

#[test]
fn empty_file_supported_in_all_modes() {
    let tmp = TempDir::new("empty");
    let empty_file = tmp.path().join("empty.bin");
    fs::write(&empty_file, []).unwrap();

    // 2D
    let out_2d = tmp.path().join("empty.ppm");
    assert!(cli_cmd()
        .args([
            empty_file.to_str().unwrap(),
            "--mode",
            "2d",
            "-o",
            out_2d.to_str().unwrap(),
        ])
        .status()
        .unwrap()
        .success());
    let ppm = fs::read_to_string(&out_2d).unwrap();
    assert!(ppm.starts_with("P3\n256 256\n255\n"));
    assert_eq!(ppm.lines().count(), 259);
    // All pixels should be 0
    for line in ppm.lines().skip(3) {
        assert!(line.split_whitespace().all(|tok| tok == "0"));
    }

    // 3D
    let out_3d = tmp.path().join("empty_3d.html");
    assert!(cli_cmd()
        .args([
            empty_file.to_str().unwrap(),
            "--mode",
            "3d",
            "-o",
            out_3d.to_str().unwrap(),
        ])
        .status()
        .unwrap()
        .success());
    let html_3d = fs::read_to_string(&out_3d).unwrap();
    assert!(html_3d.contains(r#"const DATA_B64 = "";"#));
    assert!(html_3d.contains("0 bytes"));

    // Minimap
    let out_mm = tmp.path().join("empty_mm.html");
    assert!(cli_cmd()
        .args([
            empty_file.to_str().unwrap(),
            "--mode",
            "minimap",
            "-o",
            out_mm.to_str().unwrap(),
        ])
        .status()
        .unwrap()
        .success());
    let html_mm = fs::read_to_string(&out_mm).unwrap();
    assert!(html_mm.contains("File size: 0 bytes"));
    assert!(html_mm.contains("const binData = {};"));
}

#[test]
fn parallel_batch_dir_processing() {
    let tmp = TempDir::new("batch");
    let in_dir = tmp.path().join("bins");
    let out_dir = tmp.path().join("ppms");
    fs::create_dir_all(&in_dir).unwrap();
    // Create a nested directory that should be ignored (non-recursive depth 1)
    fs::create_dir_all(in_dir.join("nested")).unwrap();
    fs::write(in_dir.join("nested/ignored.bin"), [1u8, 2, 3, 4]).unwrap();

    let names = [
        "alpha.bin",
        "beta.bin",
        "gamma.bin",
        "delta.bin",
        "empty.bin",
    ];
    for (i, name) in names.iter().enumerate() {
        let payload: Vec<u8> = if *name == "empty.bin" {
            Vec::new()
        } else {
            (0..2048)
                .map(|j| ((j * (i + 3) + i * 17) % 256) as u8)
                .collect()
        };
        fs::write(in_dir.join(name), payload).unwrap();
    }

    let output = cli_cmd()
        .args([
            "--batch-dir",
            in_dir.to_str().unwrap(),
            "--output-dir",
            out_dir.to_str().unwrap(),
            "--jobs",
            "3",
            "--mode",
            "2d",
            "--scale",
            "log",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "batch failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    for name in &names {
        let ppm_path = out_dir.join(format!("{name}.ppm"));
        assert!(ppm_path.exists(), "missing output {}", ppm_path.display());
        let content = fs::read_to_string(&ppm_path).unwrap();
        assert!(content.starts_with("P3\n256 256\n255\n"));
        assert_eq!(content.lines().count(), 259);
    }
    assert!(!out_dir.join("ignored.bin.ppm").exists());
    assert!(!out_dir.join("nested.ppm").exists());
}

#[test]
fn ppm_labels_subcommand_generates_ssa() {
    let tmp = TempDir::new("ppm-labels");
    let ppm_dir = tmp.path().join("frames");
    fs::create_dir_all(&ppm_dir).unwrap();
    fs::write(ppm_dir.join("a.ppm"), "P3\n# comment\n256 256\n255\n").unwrap();
    fs::write(ppm_dir.join("b,test.ppm"), "P3\n256 256\n255\n").unwrap();
    let ssa_path = tmp.path().join("labels.ssa");

    let output = cli_cmd()
        .args([
            "ppm-labels",
            "--ppm-dir",
            ppm_dir.to_str().unwrap(),
            "--framerate",
            "4",
            "--output",
            ssa_path.to_str().unwrap(),
            "--pad",
            "60",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "ppm-labels failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let ssa = fs::read_to_string(&ssa_path).unwrap();
    assert!(ssa.contains("PlayResX: 256"));
    assert!(ssa.contains("PlayResY: 316"));
    assert!(ssa.contains("Dialogue: 0,0:00:00.00,0:00:00.25,Label,,0,0,20,,a.ppm"));
    assert!(ssa.contains(r"Dialogue: 0,0:00:00.25,0:00:00.50,Label,,0,0,20,,b\,test.ppm"));
}

#[test]
fn rejects_output_input_collisions() {
    let tmp = TempDir::new("collisions");
    let dir = tmp.path().join("same");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a"), [1u8, 2, 3, 4]).unwrap();
    let sentinel = b"DO NOT OVERWRITE";
    fs::write(dir.join("a.ppm"), sentinel).unwrap();

    // Same-directory batch collision: `a` -> `a.ppm` collides with input `a.ppm`
    let batch_same = cli_cmd()
        .args([
            "--batch-dir",
            dir.to_str().unwrap(),
            "--output-dir",
            dir.to_str().unwrap(),
            "--mode",
            "2d",
        ])
        .output()
        .unwrap();
    assert!(
        !batch_same.status.success(),
        "expected batch same-dir collision to be rejected"
    );
    assert_eq!(fs::read(dir.join("a.ppm")).unwrap(), sentinel);

    // Single-file collision: input == output
    let single = cli_cmd()
        .args([
            "--mode",
            "2d",
            "-o",
            dir.join("a.ppm").to_str().unwrap(),
            dir.join("a.ppm").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        !single.status.success(),
        "expected single-file collision to be rejected"
    );
    assert_eq!(fs::read(dir.join("a.ppm")).unwrap(), sentinel);

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;

        // Directory symlink alias collision: output-dir symlinks to batch-dir
        let alias_dir = tmp.path().join("alias_out");
        symlink(&dir, &alias_dir).unwrap();
        let batch_alias = cli_cmd()
            .args([
                "--batch-dir",
                dir.to_str().unwrap(),
                "--output-dir",
                alias_dir.to_str().unwrap(),
                "--mode",
                "2d",
            ])
            .output()
            .unwrap();
        assert!(
            !batch_alias.status.success(),
            "expected symlinked directory alias collision to be rejected"
        );
        assert_eq!(fs::read(dir.join("a.ppm")).unwrap(), sentinel);

        // Symlinked output file pointing to an input file
        let separate_out = tmp.path().join("separate_out");
        fs::create_dir_all(&separate_out).unwrap();
        symlink(dir.join("a.ppm"), separate_out.join("a.ppm")).unwrap();
        let batch_link_file = cli_cmd()
            .args([
                "--batch-dir",
                dir.to_str().unwrap(),
                "--output-dir",
                separate_out.to_str().unwrap(),
                "--mode",
                "2d",
            ])
            .output()
            .unwrap();
        assert!(
            !batch_link_file.status.success(),
            "expected symlinked output file collision to be rejected"
        );
        assert_eq!(fs::read(dir.join("a.ppm")).unwrap(), sentinel);
    }
}

#[test]
fn minimap_html_includes_accessible_byte_selector() {
    let tmp = TempDir::new("minimap-a11y");
    let input = tmp.path().join("sample.bin");
    fs::write(&input, [0u8, 65, 65, 255]).unwrap();
    let out = tmp.path().join("minimap.html");

    let res = cli_cmd()
        .args([
            "--mode",
            "minimap",
            "-o",
            out.to_str().unwrap(),
            input.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(res.status.success());

    let html = fs::read_to_string(&out).unwrap();
    assert!(html.contains(r#"<label for="byte-select">"#));
    assert!(html.contains(r#"<select id="byte-select">"#));
    assert!(html.contains(r#"tabindex="0" role="slider""#));
    assert!(html.contains(r#"aria-live="polite""#));
}
