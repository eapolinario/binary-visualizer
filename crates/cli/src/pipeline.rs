use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, ErrorKind};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use binary_visualizer_core::{
    MinimapAccumulator, MinimapAnalysis, PairAccumulator, PairAnalysis, Scale, TripletAccumulator,
    TripletAnalysis,
};

use crate::args::{CliConfig, Mode};
use crate::render::{write_3d_html, write_minimap_html, write_ppm};

const STREAM_BUF_CAPACITY: usize = 256 * 1024;

pub fn stream_pairs(path: &Path) -> io::Result<PairAnalysis> {
    let file = File::open(path)?;
    let mut reader = BufReader::with_capacity(STREAM_BUF_CAPACITY, file);
    let mut acc = PairAccumulator::new();
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            break;
        }
        acc.push(buf);
        let n = buf.len();
        reader.consume(n);
    }
    Ok(acc.finish())
}

pub fn stream_triplets(path: &Path, max_points: usize) -> io::Result<TripletAnalysis> {
    let file = File::open(path)?;
    let mut reader = BufReader::with_capacity(STREAM_BUF_CAPACITY, file);
    let mut acc = TripletAccumulator::new();
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            break;
        }
        acc.push(buf);
        let n = buf.len();
        reader.consume(n);
    }
    Ok(acc.finish(max_points))
}

pub fn stream_minimap(path: &Path, num_bins: usize) -> io::Result<MinimapAnalysis> {
    let file = File::open(path)?;
    let file_size = file.metadata()?.len();
    let mut acc = MinimapAccumulator::new(file_size, num_bins)
        .map_err(|msg| io::Error::new(io::ErrorKind::InvalidInput, msg))?;
    let mut reader = BufReader::with_capacity(STREAM_BUF_CAPACITY, file);
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            break;
        }
        acc.push(buf);
        let n = buf.len();
        reader.consume(n);
    }
    Ok(acc.finish())
}

pub fn process_file(
    input: &Path,
    output: &Path,
    mode: Mode,
    scale: Scale,
    max_points: usize,
    bins: usize,
) -> io::Result<()> {
    match mode {
        Mode::Pairs2D => {
            let analysis = stream_pairs(input)?;
            write_ppm(&analysis, scale, output)?;
        }
        Mode::Triplets3D => {
            let analysis = stream_triplets(input, max_points)?;
            let label = input
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| input.display().to_string());
            write_3d_html(&analysis, scale, &label, output)?;
        }
        Mode::Minimap => {
            let analysis = stream_minimap(input, bins)?;
            write_minimap_html(&analysis, scale, output)?;
        }
    }
    Ok(())
}

pub fn run(config: &CliConfig) -> Result<(), String> {
    if let Some(ref batch_dir) = config.batch_dir {
        run_batch(batch_dir, config)
    } else {
        let input = config
            .input
            .as_deref()
            .ok_or_else(|| "missing input file path".to_string())?;
        let output = config.resolved_single_output(input);
        process_file(
            input,
            &output,
            config.mode,
            config.scale,
            config.max_points,
            config.bins,
        )
        .map_err(|e| format!("failed to process '{}': {e}", input.display()))
    }
}

fn run_batch(batch_dir: &Path, config: &CliConfig) -> Result<(), String> {
    if !batch_dir.exists() {
        return Err(format!(
            "batch directory '{}' does not exist",
            batch_dir.display()
        ));
    }
    if !batch_dir.is_dir() {
        return Err(format!(
            "batch path '{}' is not a directory",
            batch_dir.display()
        ));
    }

    let output_dir = config
        .output_dir
        .clone()
        .unwrap_or_else(|| PathBuf::from("."));
    fs::create_dir_all(&output_dir).map_err(|e| {
        format!(
            "failed to create output directory '{}': {e}",
            output_dir.display()
        )
    })?;

    let mut files: Vec<PathBuf> = Vec::new();
    let entries = fs::read_dir(batch_dir).map_err(|e| {
        format!(
            "failed to read batch directory '{}': {e}",
            batch_dir.display()
        )
    })?;

    for entry_res in entries {
        let entry = entry_res.map_err(|e| format!("failed to read directory entry: {e}"))?;
        let path = entry.path();
        // Follow symlinks so symlinked binaries are processed just like `find -L -type f`.
        if let Ok(meta) = fs::metadata(&path) {
            if meta.is_file() {
                match File::open(&path) {
                    Ok(_) => files.push(path),
                    Err(e) if e.kind() == ErrorKind::PermissionDenied => {
                        eprintln!("Skipping unreadable file '{}': {e}", path.display());
                    }
                    Err(e) => {
                        return Err(format!("failed to open '{}': {e}", path.display()));
                    }
                }
            }
        }
    }

    files.sort();
    if files.is_empty() {
        return Ok(());
    }

    let requested_jobs = if config.jobs == 0 {
        std::thread::available_parallelism()
            .map(NonZeroUsize::get)
            .unwrap_or(1)
    } else {
        config.jobs
    };
    let worker_count = requested_jobs.min(files.len()).max(1);

    let next_idx = AtomicUsize::new(0);
    let errors: Mutex<Vec<(PathBuf, String)>> = Mutex::new(Vec::new());
    let ext = config.mode.extension();

    std::thread::scope(|scope| {
        for _ in 0..worker_count {
            let files_ref = &files;
            let next_ref = &next_idx;
            let errors_ref = &errors;
            let output_dir_ref = &output_dir;

            scope.spawn(move || loop {
                let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                if idx >= files_ref.len() {
                    break;
                }
                let input = &files_ref[idx];
                let Some(file_name) = input.file_name() else {
                    continue;
                };
                let mut out_name = OsString::from(file_name);
                out_name.push(".");
                out_name.push(ext);
                let output = output_dir_ref.join(out_name);
                if let Err(err) = process_file(
                    input,
                    &output,
                    config.mode,
                    config.scale,
                    config.max_points,
                    config.bins,
                ) {
                    if let Ok(mut guard) = errors_ref.lock() {
                        guard.push((input.clone(), err.to_string()));
                    }
                }
            });
        }
    });

    let collected = errors.into_inner().unwrap_or_default();
    if !collected.is_empty() {
        let mut msg = format!(
            "{} file(s) failed during batch processing:",
            collected.len()
        );
        for (path, err) in collected {
            msg.push_str(&format!("\n  {}: {err}", path.display()));
        }
        return Err(msg);
    }

    Ok(())
}
