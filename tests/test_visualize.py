# /// script
# dependencies = [
#   "plotly",
#   "pytest",
#   "tqdm",
# ]
# ///

import base64
import re
import sys
from collections import defaultdict
from pathlib import Path
from unittest.mock import patch

import pytest

import visualize


def test_counts_expected_pairs(tmp_path: Path) -> None:
    data = bytes([0, 1, 2, 3, 2])
    target = tmp_path / "sample.bin"
    target.write_bytes(data)

    counts = visualize.scan_pairs(target)
    expected = {
        (0, 1): 1,
        (1, 2): 1,
        (2, 3): 1,
        (3, 2): 1,
    }

    assert dict(counts) == expected
    assert visualize.max_count(counts) == 1


def test_counts_expected_triplets(tmp_path: Path) -> None:
    data = bytes([0, 1, 2, 3, 2, 1])
    target = tmp_path / "sample.bin"
    target.write_bytes(data)

    counts = visualize.scan_triplets(target)
    expected = {
        (0, 1, 2): 1,
        (1, 2, 3): 1,
        (2, 3, 2): 1,
        (3, 2, 1): 1,
    }

    assert dict(counts) == expected
    assert visualize.max_count_3d(counts) == 1


def test_triplets_chunk_boundary(tmp_path: Path) -> None:
    # Test that triplets are correctly tracked across chunk boundaries
    # We can't easily test 1GB chunks, but the logic should handle small boundaries
    data = bytes([5, 6, 7, 8])
    target = tmp_path / "sample.bin"
    target.write_bytes(data)

    counts = visualize.scan_triplets(target)
    expected = {
        (5, 6, 7): 1,
        (6, 7, 8): 1,
    }

    assert dict(counts) == expected


def test_scan_pairs_edge_cases(tmp_path: Path) -> None:
    empty = tmp_path / "empty.bin"
    empty.write_bytes(b"")
    assert dict(visualize.scan_pairs(empty)) == {}

    one_byte = tmp_path / "one.bin"
    one_byte.write_bytes(b"\x42")
    assert dict(visualize.scan_pairs(one_byte)) == {}

    two_bytes = tmp_path / "two.bin"
    two_bytes.write_bytes(b"\x01\xff")
    assert dict(visualize.scan_pairs(two_bytes)) == {(1, 255): 1}


def test_scan_pairs_chunk_boundaries(tmp_path: Path) -> None:
    data = bytes((i * 53 + 17) % 256 for i in range(131))
    target = tmp_path / "pairs_chunks.bin"
    target.write_bytes(data)

    expected: dict[tuple[int, int], int] = defaultdict(int)
    for i in range(len(data) - 1):
        expected[(data[i], data[i + 1])] += 1

    for chunk_size in (1, 2, 3, 4, 5, 7, 8, 16, 64):
        counts = visualize.scan_pairs(target, chunk_size=chunk_size, show_progress=False)
        assert isinstance(counts, defaultdict)
        assert dict(counts) == dict(expected)


def test_scan_triplets_edge_cases(tmp_path: Path) -> None:
    for size in (0, 1, 2):
        target = tmp_path / f"small_{size}.bin"
        target.write_bytes(bytes(range(size)))
        assert dict(visualize.scan_triplets(target)) == {}

    three_bytes = tmp_path / "three.bin"
    three_bytes.write_bytes(b"\xaa\xbb\xcc")
    assert dict(visualize.scan_triplets(three_bytes)) == {(0xAA, 0xBB, 0xCC): 1}


def test_scan_triplets_chunk_boundaries(tmp_path: Path) -> None:
    data = bytes((i * 71 + 29) % 256 for i in range(137))
    target = tmp_path / "triplets_chunks.bin"
    target.write_bytes(data)

    expected: dict[tuple[int, int, int], int] = defaultdict(int)
    for i in range(len(data) - 2):
        expected[(data[i], data[i + 1], data[i + 2])] += 1

    for chunk_size in (1, 2, 3, 4, 5, 7, 8, 16, 64):
        counts = visualize.scan_triplets(
            target, chunk_size=chunk_size, show_progress=False
        )
        assert isinstance(counts, defaultdict)
        assert dict(counts) == dict(expected)


def test_write_threejs_3d(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    data = bytes([10, 20, 30, 10, 20, 30, 15, 25, 35])
    input_file = tmp_path / "test.bin"
    input_file.write_bytes(data)

    counts = visualize.scan_triplets(input_file, show_progress=False)
    peak = visualize.max_count_3d(counts)
    output_path = tmp_path / "output_threejs.ppm"

    # Three.js renderer must not require Plotly.
    monkeypatch.setattr(visualize, "PLOTLY_AVAILABLE", False)
    visualize.write_threejs_3d(counts, peak, output_path, "log")

    html_path = output_path.with_suffix(".html")
    assert html_path.exists()
    content = html_path.read_text(encoding="utf-8")

    assert "<!DOCTYPE html>" in content
    assert "3D Byte Triplet Visualization (log scale)" in content
    assert "OrbitControls" in content
    assert "viridis" in content
    assert "BoxGeometry(256, 256, 256)" in content
    assert "X (1st)" in content
    assert "plotly" not in content.lower()

    match = re.search(r'const DATA_B64 = "([A-Za-z0-9+/=]*)";', content)
    assert match is not None
    raw = base64.b64decode(match.group(1))
    assert len(raw) == len(counts) * 4

    decoded = {
        (raw[i], raw[i + 1], raw[i + 2]): raw[i + 3]
        for i in range(0, len(raw), 4)
    }
    expected = {
        coords: visualize.brightness(count, peak, "log")
        for coords, count in counts.items()
    }
    assert decoded == expected


def test_write_threejs_3d_sampling_and_empty(tmp_path: Path) -> None:
    counts: visualize.Grid3DCounts = defaultdict(
        int,
        {
            (1, 2, 3): 50,
            (4, 5, 6): 10,
            (7, 8, 9): 100,
        },
    )
    sampled_out = tmp_path / "sampled.html"
    visualize.write_threejs_3d(counts, 100, sampled_out, "linear", max_points=2)
    content = sampled_out.read_text(encoding="utf-8")
    assert "2 of 3 unique triplets" in content

    match = re.search(r'const DATA_B64 = "([A-Za-z0-9+/=]*)";', content)
    assert match is not None
    raw = base64.b64decode(match.group(1))
    kept_coords = {(raw[i], raw[i + 1], raw[i + 2]) for i in range(0, len(raw), 4)}
    assert kept_coords == {(7, 8, 9), (1, 2, 3)}

    empty_out = tmp_path / "empty.html"
    visualize.write_threejs_3d(defaultdict(int), 0, empty_out, "log")
    assert empty_out.exists()
    assert 'const DATA_B64 = "";' in empty_out.read_text(encoding="utf-8")


def test_write_plotly_3d(tmp_path: Path) -> None:
    # Create a simple 3D volume with a few triplets
    data = bytes([10, 20, 30, 10, 20, 30, 15, 25, 35])
    input_file = tmp_path / "test.bin"
    input_file.write_bytes(data)

    counts = visualize.scan_triplets(input_file)
    peak = visualize.max_count_3d(counts)

    output_path = tmp_path / "output_3d.html"

    # Plotly is now a required dependency, so this should not raise ImportError
    visualize.write_plotly_3d(counts, peak, output_path, "linear")

    # Check that HTML file was created
    assert output_path.exists()

    # Verify it's a valid HTML file with Plotly content
    content = output_path.read_text()
    assert "<html>" in content.lower()
    assert "plotly" in content.lower()
    assert "3D Byte Triplet Visualization" in content


def test_3d_mode_integration(tmp_path: Path) -> None:
    """Integration test for 3D mode execution via main() for both renderers."""
    data = bytes([5, 10, 15, 20, 25, 30, 35, 40])
    input_file = tmp_path / "test_binary.bin"
    input_file.write_bytes(data)

    # Default renderer: lightweight Three.js HTML
    threejs_output = tmp_path / "test_3d_default.ppm"
    with patch.object(
        sys,
        "argv",
        [
            "visualize.py",
            str(input_file),
            "--mode",
            "3d",
            "--scale",
            "linear",
            "-o",
            str(threejs_output),
        ],
    ):
        visualize.main()

    threejs_html = threejs_output.with_suffix(".html")
    assert threejs_html.exists()
    threejs_content = threejs_html.read_text(encoding="utf-8")
    assert "OrbitControls" in threejs_content
    assert "3D Byte Triplet Visualization" in threejs_content
    assert "linear scale" in threejs_content.lower()

    # Explicit Plotly renderer
    plotly_output = tmp_path / "test_3d_plotly.ppm"
    with patch.object(
        sys,
        "argv",
        [
            "visualize.py",
            str(input_file),
            "--mode",
            "3d",
            "--renderer",
            "plotly",
            "--scale",
            "linear",
            "-o",
            str(plotly_output),
        ],
    ):
        visualize.main()

    plotly_html = plotly_output.with_suffix(".html")
    assert plotly_html.exists()
    plotly_content = plotly_html.read_text(encoding="utf-8")
    assert "<html>" in plotly_content.lower()
    assert "plotly" in plotly_content.lower()
    assert "3D Byte Triplet Visualization" in plotly_content
    assert "linear scale" in plotly_content.lower()


def test_batch_dir_execution(tmp_path: Path) -> None:
    """Verify --batch-dir processes regular files in sequential and parallel modes."""
    batch_dir = tmp_path / "bins"
    batch_dir.mkdir()
    (batch_dir / "alpha").write_bytes(bytes([0, 1, 2, 3, 4, 5]))
    (batch_dir / "beta.bin").write_bytes(bytes([10, 20, 30, 10, 20, 30]))
    (batch_dir / "subdir").mkdir()
    (batch_dir / "subdir" / "ignored.bin").write_bytes(bytes([1, 2, 3, 4]))

    symlink_target = tmp_path / "linked_target.bin"
    symlink_target.write_bytes(bytes([7, 8, 9, 10]))
    (batch_dir / "gamma_link").symlink_to(symlink_target)
    (batch_dir / "broken_link").symlink_to(tmp_path / "missing_file.bin")

    # Sequential 2D batch
    out_seq = tmp_path / "out_2d_seq"
    with patch.object(
        sys,
        "argv",
        [
            "visualize.py",
            "--batch-dir",
            str(batch_dir),
            "--output-dir",
            str(out_seq),
            "--mode",
            "2d",
            "--scale",
            "log",
            "--jobs",
            "1",
        ],
    ):
        visualize.main()

    expected_ppm_names = {"alpha.ppm", "beta.bin.ppm", "gamma_link.ppm"}
    assert {p.name for p in out_seq.iterdir()} == expected_ppm_names
    for name in expected_ppm_names:
        assert (out_seq / name).read_text(encoding="ascii").startswith("P3\n256 256\n255\n")

    # Parallel 2D batch (--jobs 2) must produce identical outputs
    out_par = tmp_path / "out_2d_par"
    with patch.object(
        sys,
        "argv",
        [
            "visualize.py",
            "--batch-dir",
            str(batch_dir),
            "--output-dir",
            str(out_par),
            "--mode",
            "2d",
            "--scale",
            "log",
            "--jobs",
            "2",
        ],
    ):
        visualize.main()

    assert {p.name for p in out_par.iterdir()} == expected_ppm_names
    for name in expected_ppm_names:
        assert (out_par / name).read_text(encoding="ascii") == (
            out_seq / name
        ).read_text(encoding="ascii")

    # 3D batch with --jobs 0 (auto CPU count) and default threejs renderer
    out_3d = tmp_path / "out_3d"
    with patch.object(
        sys,
        "argv",
        [
            "visualize.py",
            "--batch-dir",
            str(batch_dir),
            "--output-dir",
            str(out_3d),
            "--mode",
            "3d",
            "--scale",
            "sqrt",
            "--jobs",
            "0",
        ],
    ):
        visualize.main()

    expected_html_names = {"alpha.html", "beta.bin.html", "gamma_link.html"}
    assert {p.name for p in out_3d.iterdir()} == expected_html_names
    for name in expected_html_names:
        content = (out_3d / name).read_text(encoding="utf-8")
        assert "OrbitControls" in content
        assert "sqrt scale" in content.lower()


def test_parse_args_validation(tmp_path: Path) -> None:
    sample = tmp_path / "sample.bin"
    out_dir = tmp_path / "out"

    with pytest.raises(SystemExit):
        visualize.parse_args([])

    with pytest.raises(SystemExit):
        visualize.parse_args([str(sample), "--batch-dir", str(tmp_path), "--output-dir", str(out_dir)])

    with pytest.raises(SystemExit):
        visualize.parse_args(["--batch-dir", str(tmp_path)])

    with pytest.raises(SystemExit):
        visualize.parse_args([str(sample), "--output-dir", str(out_dir)])

    with pytest.raises(SystemExit):
        visualize.parse_args(["--batch-dir", str(tmp_path), "--output-dir", str(out_dir), "--jobs", "-1"])


def test_scan_byte_bins(tmp_path: Path) -> None:
    data = bytes([0, 1, 2, 0, 1, 0])
    target = tmp_path / "sample.bin"
    target.write_bytes(data)

    num_bins = 6
    bin_data, freq, file_size = visualize.scan_byte_bins(target, num_bins=num_bins)

    assert file_size == 6
    assert freq[0] == 3
    assert freq[1] == 2
    assert freq[2] == 1
    assert freq[3] == 0
    assert bin_data[0] == [1, 0, 0, 1, 0, 1]
    assert bin_data[1] == [0, 1, 0, 0, 1, 0]
    assert bin_data[2] == [0, 0, 1, 0, 0, 0]
    # Byte value 3 never appears
    assert 3 not in bin_data


def test_scan_byte_bins_matches_integer_formula(tmp_path: Path) -> None:
    data = bytes((i * 37 + 13) % 256 for i in range(137))
    target = tmp_path / "sample.bin"
    target.write_bytes(data)

    for num_bins in (1, 7, 16, 1024):
        bin_data, freq, file_size = visualize.scan_byte_bins(target, num_bins=num_bins)
        assert file_size == len(data)

        expected_bins: dict[int, list[int]] = {}
        expected_freq = [0] * 256
        for offset, byte_val in enumerate(data):
            expected_freq[byte_val] += 1
            idx = offset * num_bins // file_size
            expected_bins.setdefault(byte_val, [0] * num_bins)[idx] += 1

        assert freq == expected_freq
        assert bin_data == expected_bins


def test_scan_byte_bins_empty(tmp_path: Path) -> None:
    target = tmp_path / "empty.bin"
    target.write_bytes(b"")

    bin_data, freq, file_size = visualize.scan_byte_bins(target)

    assert file_size == 0
    assert bin_data == {}
    assert freq == [0] * 256


def test_write_minimap_html(tmp_path: Path) -> None:
    data = bytes([10, 20, 30, 10, 20, 10])
    input_file = tmp_path / "test.bin"
    input_file.write_bytes(data)

    num_bins = 64
    bin_data, freq, file_size = visualize.scan_byte_bins(input_file, num_bins=num_bins)
    output_path = tmp_path / "minimap.html"

    visualize.write_minimap_html(
        bin_data, freq, file_size, output_path, "log", num_bins=num_bins
    )

    assert output_path.exists()
    content = output_path.read_text()
    assert "Binary Minimap" in content
    assert "log" in content
    assert "minimap" in content.lower()
    assert f'<canvas id="locbar" width="{num_bins}" height="48"></canvas>' in content
    assert f"const numBins = {num_bins};" in content


def test_write_minimap_html_empty(tmp_path: Path) -> None:
    input_file = tmp_path / "empty.bin"
    input_file.write_bytes(b"")

    bin_data, freq, file_size = visualize.scan_byte_bins(input_file)
    output_path = tmp_path / "empty_minimap.html"

    visualize.write_minimap_html(bin_data, freq, file_size, output_path, "linear")

    assert output_path.exists()
    content = output_path.read_text()
    assert "File size: 0 bytes" in content
    assert '<canvas id="locbar" width="1024" height="48"></canvas>' in content


def test_minimap_mode_integration(tmp_path: Path) -> None:
    """Integration test for full minimap mode execution via main()."""
    import sys
    from unittest.mock import patch

    data = bytes([5, 10, 15, 20, 25, 30, 35, 40])
    input_file = tmp_path / "test_binary.bin"
    input_file.write_bytes(data)

    output_file = tmp_path / "test_minimap_output.ppm"

    test_args = [
        "visualize.py",
        str(input_file),
        "--mode", "minimap",
        "--scale", "sqrt",
        "-o", str(output_file),
    ]

    with patch.object(sys, "argv", test_args):
        visualize.main()

    html_output = output_file.with_suffix(".html")
    assert html_output.exists()

    content = html_output.read_text()
    assert "Binary Minimap" in content
    assert "sqrt" in content
