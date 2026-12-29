use std::collections::HashSet;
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

fn resolve_destination_identity(output: &Path) -> io::Result<PathBuf> {
    if output.exists() {
        return fs::canonicalize(output);
    }
    let parent = match output.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let canon_parent = fs::canonicalize(parent)?;
    match output.file_name() {
        Some(name) => Ok(canon_parent.join(name)),
        None => Ok(canon_parent),
    }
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

        if let Ok(canon_input) = fs::canonicalize(input) {
            if let Ok(canon_output) = resolve_destination_identity(&output) {
                if canon_input == canon_output {
                    return Err(format!(
                        "output path '{}' collides with input path '{}'",
                        output.display(),
                        input.display()
                    ));
                }
            }
        }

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

    // Validate all batch destinations against every input path (accounting for
    // directory aliases and symlinks) BEFORE starting any worker threads.
    let canon_batch_dir = fs::canonicalize(batch_dir).map_err(|e| {
        format!(
            "failed to canonicalize batch directory '{}': {e}",
            batch_dir.display()
        )
    })?;
    let canon_output_dir = fs::canonicalize(&output_dir).map_err(|e| {
        format!(
            "failed to canonicalize output directory '{}': {e}",
            output_dir.display()
        )
    })?;

    let mut input_identities: HashSet<PathBuf> = HashSet::with_capacity(files.len() * 2);
    for input in &files {
        if let Some(name) = input.file_name() {
            input_identities.insert(canon_batch_dir.join(name));
        }
        let canon_target = fs::canonicalize(input).map_err(|e| {
            format!(
                "failed to canonicalize input file '{}': {e}",
                input.display()
            )
        })?;
        input_identities.insert(canon_target);
    }

    let ext = config.mode.extension();
    let mut tasks: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(files.len());
    let mut seen_outputs: HashSet<PathBuf> = HashSet::with_capacity(files.len());

    for input in files {
        let Some(file_name) = input.file_name() else {
            continue;
        };
        let mut out_name = OsString::from(file_name);
        out_name.push(".");
        out_name.push(ext);
        let output = output_dir.join(&out_name);
        let entry_dest = canon_output_dir.join(&out_name);

        if input_identities.contains(&entry_dest) {
            return Err(format!(
                "refusing to overwrite input file: batch output '{}' collides with an input in '{}'",
                output.display(),
                batch_dir.display()
            ));
        }

        // Also check symlink targets when the destination already exists.
        if output.exists() {
            let canon_dest = fs::canonicalize(&output).map_err(|e| {
                format!(
                    "failed to canonicalize existing output '{}': {e}",
                    output.display()
                )
            })?;
            if input_identities.contains(&canon_dest) {
                return Err(format!(
                    "refusing to overwrite input file: batch output '{}' resolves to input '{}'",
                    output.display(),
                    canon_dest.display()
                ));
            }
            if !seen_outputs.insert(canon_dest) {
                return Err(format!(
                    "duplicate batch output destination '{}'",
                    output.display()
                ));
            }
        } else if !seen_outputs.insert(entry_dest) {
            return Err(format!(
                "duplicate batch output destination '{}'",
                output.display()
            ));
        }

        tasks.push((input, output));
    }

    let requested_jobs = if config.jobs == 0 {
        std::thread::available_parallelism()
            .map(NonZeroUsize::get)
            .unwrap_or(1)
    } else {
        config.jobs
    };
    let worker_count = requested_jobs.min(tasks.len()).max(1);

    let next_idx = AtomicUsize::new(0);
    let errors: Mutex<Vec<(PathBuf, String)>> = Mutex::new(Vec::new());

    std::thread::scope(|scope| {
        for _ in 0..worker_count {
            let tasks_ref = &tasks;
            let next_ref = &next_idx;
            let errors_ref = &errors;

            scope.spawn(move || loop {
                let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                if idx >= tasks_ref.len() {
                    break;
                }
                let (input, output) = &tasks_ref[idx];
                if let Err(err) = process_file(
                    input,
                    output,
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
