//! Generate an Advanced Substation Alpha (`.ssa`) subtitle track that labels
//! each PPM frame in a directory with its filename for `ffmpeg` video output.

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

pub const DEFAULT_LABEL_PAD: u32 = 60;

#[derive(Debug, Clone, PartialEq)]
pub struct PpmLabelsConfig {
    pub ppm_dir: PathBuf,
    pub framerate: f64,
    pub output: PathBuf,
    pub pad: u32,
}

fn ppm_dimensions(path: &Path) -> Result<(u32, u32), String> {
    let file = File::open(path).map_err(|e| format!("failed to open '{}': {e}", path.display()))?;
    let mut reader = BufReader::new(file);

    let mut magic_line = Vec::new();
    reader
        .read_until(b'\n', &mut magic_line)
        .map_err(|e| format!("failed to read header of '{}': {e}", path.display()))?;
    let magic = String::from_utf8_lossy(&magic_line).trim().to_string();
    if magic != "P3" && magic != "P6" {
        return Err(format!(
            "unsupported PPM magic '{magic}' in {}",
            path.display()
        ));
    }

    let mut tokens: Vec<String> = Vec::with_capacity(3);
    while tokens.len() < 3 {
        let mut line = Vec::new();
        let n = reader
            .read_until(b'\n', &mut line)
            .map_err(|e| format!("failed to read dimensions of '{}': {e}", path.display()))?;
        if n == 0 {
            break;
        }
        let text = String::from_utf8_lossy(&line);
        let without_comment = text.split('#').next().unwrap_or("");
        for part in without_comment.split_whitespace() {
            tokens.push(part.to_string());
        }
    }

    if tokens.len() < 3 {
        return Err(format!(
            "unable to determine dimensions for {}",
            path.display()
        ));
    }

    let width = tokens[0]
        .parse::<u32>()
        .map_err(|_| format!("invalid PPM width '{}' in {}", tokens[0], path.display()))?;
    let height = tokens[1]
        .parse::<u32>()
        .map_err(|_| format!("invalid PPM height '{}' in {}", tokens[1], path.display()))?;
    Ok((width, height))
}

pub fn format_ssa_time(seconds: f64) -> String {
    let total_cs = (seconds.max(0.0) * 100.0).round() as u64;
    let cs = total_cs % 100;
    let total_secs = total_cs / 100;
    let secs = total_secs % 60;
    let total_mins = total_secs / 60;
    let mins = total_mins % 60;
    let hours = total_mins / 60;
    format!("{hours}:{mins:02}:{secs:02}.{cs:02}")
}

pub fn ssa_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str(r"\\"),
            '{' => out.push_str(r"\{"),
            '}' => out.push_str(r"\}"),
            ',' => out.push_str(r"\,"),
            '\n' => out.push_str(r"\N"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn generate_ppm_labels(config: &PpmLabelsConfig) -> Result<(), String> {
    if !config.framerate.is_finite() || config.framerate <= 0.0 {
        return Err("framerate must be a positive finite number".to_string());
    }

    let entries = fs::read_dir(&config.ppm_dir).map_err(|e| {
        format!(
            "failed to read PPM directory '{}': {e}",
            config.ppm_dir.display()
        )
    })?;

    let mut ppm_files: Vec<PathBuf> = Vec::new();
    for entry_res in entries {
        let entry = entry_res.map_err(|e| format!("failed to read directory entry: {e}"))?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("ppm") && path.is_file() {
            ppm_files.push(path);
        }
    }
    ppm_files.sort();

    if ppm_files.is_empty() {
        return Err(format!(
            "no .ppm files found in {}",
            config.ppm_dir.display()
        ));
    }

    let (width, height) = ppm_dimensions(&ppm_files[0])?;
    let play_res_y = height.saturating_add(config.pad);

    if let Some(parent) = config.output.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                format!(
                    "failed to create output directory '{}': {e}",
                    parent.display()
                )
            })?;
        }
    }

    let file = File::create(&config.output)
        .map_err(|e| format!("failed to create '{}': {e}", config.output.display()))?;
    let mut writer = BufWriter::new(file);

    write_ssa(&mut writer, width, play_res_y, config.framerate, &ppm_files)
        .map_err(|e| format!("failed to write '{}': {e}", config.output.display()))
}

fn write_ssa<W: Write>(
    writer: &mut W,
    width: u32,
    play_res_y: u32,
    framerate: f64,
    ppm_files: &[PathBuf],
) -> io::Result<()> {
    write!(
        writer,
        "[Script Info]\n\
         ScriptType: v4.00+\n\
         PlayResX: {width}\n\
         PlayResY: {play_res_y}\n\
         ScaledBorderAndShadow: yes\n\n\
         [V4+ Styles]\n\
         Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
         Style: Label,DejaVu Sans,12,&H00FFFFFF,&H000000FF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,3,0,0,2,10,10,20,1\n\n\
         [Events]\n\
         Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n"
    )?;

    let frame_duration = 1.0 / framerate;
    for (index, ppm_path) in ppm_files.iter().enumerate() {
        let start = format_ssa_time(index as f64 * frame_duration);
        let end = format_ssa_time((index + 1) as f64 * frame_duration);
        let name = ppm_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let label = ssa_escape(&name);
        writeln!(writer, "Dialogue: 0,{start},{end},Label,,0,0,20,,{label}")?;
    }

    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_ssa_time_values() {
        assert_eq!(format_ssa_time(-1.0), "0:00:00.00");
        assert_eq!(format_ssa_time(0.0), "0:00:00.00");
        assert_eq!(format_ssa_time(0.25), "0:00:00.25");
        assert_eq!(format_ssa_time(65.5), "0:01:05.50");
        assert_eq!(format_ssa_time(3661.05), "1:01:01.05");
    }

    #[test]
    fn ssa_escape_special_chars() {
        assert_eq!(ssa_escape("a,b{c}\\d\ne"), r"a\,b\{c\}\\d\Ne");
    }
}
