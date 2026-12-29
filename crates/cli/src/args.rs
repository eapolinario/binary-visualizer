use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use binary_visualizer_core::{Scale, DEFAULT_MINIMAP_BINS};

use crate::ppm_labels::{PpmLabelsConfig, DEFAULT_LABEL_PAD};

pub const DEFAULT_MAX_POINTS: usize = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Pairs2D,
    Triplets3D,
    Minimap,
}

impl Mode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Mode::Pairs2D => "2d",
            Mode::Triplets3D => "3d",
            Mode::Minimap => "minimap",
        }
    }

    pub const fn extension(self) -> &'static str {
        match self {
            Mode::Pairs2D => "ppm",
            Mode::Triplets3D | Mode::Minimap => "html",
        }
    }
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Mode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.eq_ignore_ascii_case("2d") {
            Ok(Mode::Pairs2D)
        } else if s.eq_ignore_ascii_case("3d") {
            Ok(Mode::Triplets3D)
        } else if s.eq_ignore_ascii_case("minimap") {
            Ok(Mode::Minimap)
        } else {
            Err(format!(
                "invalid mode '{s}': expected '2d', '3d', or 'minimap'"
            ))
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CliAction {
    Help,
    Version,
    Run(CliConfig),
    PpmLabels(PpmLabelsConfig),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliConfig {
    pub input: Option<PathBuf>,
    pub output: Option<PathBuf>,
    pub mode: Mode,
    pub scale: Scale,
    pub max_points: usize,
    pub bins: usize,
    pub batch_dir: Option<PathBuf>,
    pub output_dir: Option<PathBuf>,
    pub jobs: usize,
}

impl CliConfig {
    /// Resolve the effective output file path for single-file mode: defaults to
    /// `output.ppm` (or `<output_dir>/<filename>.<ext>` when `--output-dir` is
    /// given without `-o`), and forces a `.html` suffix in `3d` and `minimap` modes.
    pub fn resolved_single_output(&self, input: &std::path::Path) -> PathBuf {
        let base = if let Some(ref out) = self.output {
            out.clone()
        } else if let Some(ref out_dir) = self.output_dir {
            let mut name = input
                .file_name()
                .map(OsString::from)
                .unwrap_or_else(|| OsString::from("output"));
            name.push(".");
            name.push(self.mode.extension());
            out_dir.join(name)
        } else {
            PathBuf::from("output.ppm")
        };

        match self.mode {
            Mode::Pairs2D => base,
            Mode::Triplets3D | Mode::Minimap => base.with_extension("html"),
        }
    }
}

pub const HELP_TEXT: &str = "\
Usage: binary-visualizer [OPTIONS] <INPUT>
       binary-visualizer --batch-dir <DIR> [OPTIONS]
       binary-visualizer ppm-labels --ppm-dir <DIR> --framerate <FPS> --output <FILE> [--pad <N>]

Visualize byte patterns in binary files as a 2D byte-pair PPM heatmap,
a 3D byte-triplet Three.js HTML point cloud, or an interactive HTML minimap.

Arguments:
  <INPUT>                  Path to the input binary file (omit when using --batch-dir)

Options:
  -o, --output <PATH>      Output file path (default: output.ppm; .html suffix for 3d/minimap)
      --mode <MODE>        Visualization mode: 2d, 3d, or minimap [default: 2d]
      --scale <SCALE>      Tone-mapping curve: log, sqrt, or linear [default: log]
      --max-points <N>     Maximum triplets to render in 3d mode (0 = unlimited) [default: 100000]
      --bins <N>           Number of positional bins in minimap mode [default: 1024]
      --batch-dir <DIR>    Process all regular files in <DIR> in parallel
      --output-dir <DIR>   Output directory for --batch-dir (default: .)
      --jobs <N>           Parallel worker threads for --batch-dir (0 = auto) [default: 0]
  -h, --help               Print help
  -V, --version            Print version

Subcommands:
  ppm-labels               Write an .ssa subtitle track labeling each PPM frame for ffmpeg
";

fn next_os_value<I>(
    flag_name: &str,
    inline: Option<OsString>,
    iter: &mut I,
) -> Result<OsString, String>
where
    I: Iterator<Item = OsString>,
{
    match inline {
        Some(v) => Ok(v),
        None => iter
            .next()
            .ok_or_else(|| format!("missing value for option '{flag_name}'")),
    }
}

fn next_str_value<I>(
    flag_name: &str,
    inline: Option<OsString>,
    iter: &mut I,
) -> Result<String, String>
where
    I: Iterator<Item = OsString>,
{
    let raw = next_os_value(flag_name, inline, iter)?;
    raw.into_string().map_err(|bad| {
        format!(
            "invalid non-UTF-8 value '{}' for option '{flag_name}'",
            bad.to_string_lossy()
        )
    })
}

enum ParsedArg {
    Flag(String, Option<OsString>),
    Positional(OsString),
}

fn classify_arg(arg: OsString) -> Result<ParsedArg, String> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let bytes = arg.as_bytes();
        if bytes.starts_with(b"--") {
            if let Some(eq_pos) = bytes.iter().position(|&b| b == b'=') {
                let flag = std::str::from_utf8(&bytes[..eq_pos])
                    .map_err(|_| {
                        format!("unknown option '{}' (try --help)", arg.to_string_lossy())
                    })?
                    .to_string();
                let val = OsStr::from_bytes(&bytes[eq_pos + 1..]).to_os_string();
                return Ok(ParsedArg::Flag(flag, Some(val)));
            }
            let flag = std::str::from_utf8(bytes)
                .map_err(|_| format!("unknown option '{}' (try --help)", arg.to_string_lossy()))?
                .to_string();
            return Ok(ParsedArg::Flag(flag, None));
        }
        if bytes.starts_with(b"-o=") {
            let val = OsStr::from_bytes(&bytes[3..]).to_os_string();
            return Ok(ParsedArg::Flag("-o".to_string(), Some(val)));
        }
        if bytes.starts_with(b"-") && bytes.len() > 1 {
            let flag = std::str::from_utf8(bytes)
                .map_err(|_| format!("unknown option '{}' (try --help)", arg.to_string_lossy()))?
                .to_string();
            return Ok(ParsedArg::Flag(flag, None));
        }
        Ok(ParsedArg::Positional(arg))
    }
    #[cfg(not(unix))]
    {
        if let Some(s) = arg.to_str() {
            if let Some(rest) = s.strip_prefix("--") {
                return match rest.split_once('=') {
                    Some((k, v)) => Ok(ParsedArg::Flag(format!("--{k}"), Some(OsString::from(v)))),
                    None => Ok(ParsedArg::Flag(s.to_string(), None)),
                };
            }
            if let Some(v) = s.strip_prefix("-o=") {
                return Ok(ParsedArg::Flag("-o".to_string(), Some(OsString::from(v))));
            }
            if s.starts_with('-') && s.len() > 1 {
                return Ok(ParsedArg::Flag(s.to_string(), None));
            }
        }
        Ok(ParsedArg::Positional(arg))
    }
}

pub fn parse_args_os<I, S>(args: I) -> Result<CliAction, String>
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    let mut iter = args.into_iter().map(Into::into).peekable();
    // Skip argv[0]
    let _program = iter.next();

    if iter.peek().and_then(|s| s.to_str()) == Some("ppm-labels") {
        iter.next();
        return parse_ppm_labels_args(&mut iter);
    }

    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut mode = Mode::Pairs2D;
    let mut scale = Scale::Log;
    let mut max_points = DEFAULT_MAX_POINTS;
    let mut bins = DEFAULT_MINIMAP_BINS;
    let mut batch_dir: Option<PathBuf> = None;
    let mut output_dir: Option<PathBuf> = None;
    let mut jobs = 0usize;
    let mut positional_only = false;

    while let Some(arg) = iter.next() {
        if positional_only {
            if input.is_some() {
                return Err(format!(
                    "unexpected extra positional argument '{}'",
                    arg.to_string_lossy()
                ));
            }
            input = Some(PathBuf::from(arg));
            continue;
        }

        if arg == OsStr::new("--") {
            positional_only = true;
            continue;
        }

        if arg == OsStr::new("-h") || arg == OsStr::new("--help") {
            return Ok(CliAction::Help);
        }

        if arg == OsStr::new("-V") || arg == OsStr::new("--version") {
            return Ok(CliAction::Version);
        }

        match classify_arg(arg)? {
            ParsedArg::Positional(pos) => {
                if input.is_some() {
                    return Err(format!(
                        "unexpected extra positional argument '{}'",
                        pos.to_string_lossy()
                    ));
                }
                input = Some(PathBuf::from(pos));
            }
            ParsedArg::Flag(flag, inline_val) => match flag.as_str() {
                "-o" | "--output" => {
                    let v = next_os_value(&flag, inline_val, &mut iter)?;
                    output = Some(PathBuf::from(v));
                }
                "--mode" => {
                    let v = next_str_value(&flag, inline_val, &mut iter)?;
                    mode = v.parse()?;
                }
                "--scale" => {
                    let v = next_str_value(&flag, inline_val, &mut iter)?;
                    scale = v
                        .parse()
                        .map_err(|e: binary_visualizer_core::ParseScaleError| e.to_string())?;
                }
                "--max-points" => {
                    let v = next_str_value(&flag, inline_val, &mut iter)?;
                    max_points = v.parse::<usize>().map_err(|_| {
                        format!("invalid --max-points value '{v}': expected non-negative integer")
                    })?;
                }
                "--bins" => {
                    let v = next_str_value(&flag, inline_val, &mut iter)?;
                    bins = v.parse::<usize>().map_err(|_| {
                        format!("invalid --bins value '{v}': expected positive integer")
                    })?;
                    if bins < 1 {
                        return Err("--bins must be >= 1".to_string());
                    }
                }
                "--batch-dir" => {
                    let v = next_os_value(&flag, inline_val, &mut iter)?;
                    batch_dir = Some(PathBuf::from(v));
                }
                "--output-dir" => {
                    let v = next_os_value(&flag, inline_val, &mut iter)?;
                    output_dir = Some(PathBuf::from(v));
                }
                "--jobs" => {
                    let v = next_str_value(&flag, inline_val, &mut iter)?;
                    jobs = v.parse::<usize>().map_err(|_| {
                        format!("invalid --jobs value '{v}': expected non-negative integer")
                    })?;
                }
                other => {
                    return Err(format!("unknown option '{other}' (try --help)"));
                }
            },
        }
    }

    match (&batch_dir, &input) {
        (Some(_), Some(_)) => {
            return Err("cannot specify both <INPUT> and --batch-dir".to_string());
        }
        (None, None) => {
            return Err(
                "missing required <INPUT> file path (or use --batch-dir <DIR>)".to_string(),
            );
        }
        _ => {}
    }

    if batch_dir.is_some() && output.is_some() {
        return Err(
            "cannot combine --batch-dir with -o/--output; use --output-dir <DIR> instead"
                .to_string(),
        );
    }

    Ok(CliAction::Run(CliConfig {
        input,
        output,
        mode,
        scale,
        max_points,
        bins,
        batch_dir,
        output_dir,
        jobs,
    }))
}

fn parse_ppm_labels_args<I>(iter: &mut I) -> Result<CliAction, String>
where
    I: Iterator<Item = OsString>,
{
    let mut ppm_dir: Option<PathBuf> = None;
    let mut framerate: Option<f64> = None;
    let mut output: Option<PathBuf> = None;
    let mut pad = DEFAULT_LABEL_PAD;

    while let Some(arg) = iter.next() {
        if arg == OsStr::new("-h") || arg == OsStr::new("--help") {
            return Ok(CliAction::Help);
        }

        match classify_arg(arg)? {
            ParsedArg::Positional(pos) => {
                return Err(format!(
                    "unknown argument '{}' for ppm-labels (try --help)",
                    pos.to_string_lossy()
                ));
            }
            ParsedArg::Flag(flag, inline_val) => match flag.as_str() {
                "--ppm-dir" => {
                    let v = next_os_value(&flag, inline_val, iter)?;
                    ppm_dir = Some(PathBuf::from(v));
                }
                "--framerate" => {
                    let v = next_str_value(&flag, inline_val, iter)?;
                    let parsed = v.parse::<f64>().map_err(|_| {
                        format!("invalid --framerate value '{v}': expected positive number")
                    })?;
                    if !parsed.is_finite() || parsed <= 0.0 {
                        return Err("--framerate must be a positive finite number".to_string());
                    }
                    framerate = Some(parsed);
                }
                "-o" | "--output" => {
                    let v = next_os_value(&flag, inline_val, iter)?;
                    output = Some(PathBuf::from(v));
                }
                "--pad" => {
                    let v = next_str_value(&flag, inline_val, iter)?;
                    pad = v.parse::<u32>().map_err(|_| {
                        format!("invalid --pad value '{v}': expected non-negative integer")
                    })?;
                }
                other => {
                    return Err(format!(
                        "unknown argument '{other}' for ppm-labels (try --help)"
                    ));
                }
            },
        }
    }

    let ppm_dir = ppm_dir.ok_or_else(|| "ppm-labels requires --ppm-dir <DIR>".to_string())?;
    let framerate = framerate.ok_or_else(|| "ppm-labels requires --framerate <FPS>".to_string())?;
    let output = output.ok_or_else(|| "ppm-labels requires --output <FILE>".to_string())?;

    Ok(CliAction::PpmLabels(PpmLabelsConfig {
        ppm_dir,
        framerate,
        output,
        pad,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_defaults_and_flags() {
        let action = parse_args_os(["binary-visualizer", "sample.bin"]).unwrap();
        let CliAction::Run(cfg) = action else {
            panic!("expected Run");
        };
        assert_eq!(cfg.input, Some(PathBuf::from("sample.bin")));
        assert_eq!(cfg.mode, Mode::Pairs2D);
        assert_eq!(cfg.scale, Scale::Log);
        assert_eq!(cfg.max_points, DEFAULT_MAX_POINTS);
        assert_eq!(cfg.bins, DEFAULT_MINIMAP_BINS);
        assert_eq!(
            cfg.resolved_single_output(std::path::Path::new("sample.bin")),
            PathBuf::from("output.ppm")
        );
    }

    #[test]
    fn parse_3d_html_suffix_replacement() {
        let action = parse_args_os([
            "binary-visualizer",
            "--mode=3d",
            "--scale",
            "sqrt",
            "--max-points",
            "5000",
            "-o",
            "out/vis.ppm",
            "input.bin",
        ])
        .unwrap();
        let CliAction::Run(cfg) = action else {
            panic!("expected Run");
        };
        assert_eq!(cfg.mode, Mode::Triplets3D);
        assert_eq!(cfg.scale, Scale::Sqrt);
        assert_eq!(cfg.max_points, 5000);
        assert_eq!(
            cfg.resolved_single_output(std::path::Path::new("input.bin")),
            PathBuf::from("out/vis.html")
        );
    }

    #[test]
    fn parse_batch_mode() {
        let action = parse_args_os([
            "binary-visualizer",
            "--batch-dir",
            "/tmp/in",
            "--output-dir",
            "/tmp/out",
            "--jobs",
            "4",
            "--mode",
            "minimap",
            "--bins",
            "256",
        ])
        .unwrap();
        let CliAction::Run(cfg) = action else {
            panic!("expected Run");
        };
        assert_eq!(cfg.batch_dir, Some(PathBuf::from("/tmp/in")));
        assert_eq!(cfg.output_dir, Some(PathBuf::from("/tmp/out")));
        assert_eq!(cfg.jobs, 4);
        assert_eq!(cfg.mode, Mode::Minimap);
        assert_eq!(cfg.bins, 256);
    }

    #[test]
    fn reject_invalid_combinations() {
        assert!(parse_args_os(["binary-visualizer"]).is_err());
        assert!(parse_args_os(["binary-visualizer", "--bins", "0", "a.bin"]).is_err());
        assert!(parse_args_os(["binary-visualizer", "--batch-dir", "d", "a.bin"]).is_err());
        assert!(parse_args_os(["binary-visualizer", "--batch-dir", "d", "-o", "out"]).is_err());
        assert!(parse_args_os(["binary-visualizer", "--mode", "4d", "a.bin"]).is_err());
        assert!(parse_args_os(["binary-visualizer", "--scale", "cube", "a.bin"]).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn parse_non_utf8_paths_on_unix() {
        use std::os::unix::ffi::OsStrExt;

        let raw_in = OsStr::from_bytes(b"/tmp/bad_\xff_in.bin").to_os_string();
        let mut raw_out_flag = b"--output=/tmp/bad_\xfe_out.ppm".to_vec();
        let raw_out_arg = OsStr::from_bytes(&raw_out_flag).to_os_string();
        raw_out_flag.clear();
        let expected_out = PathBuf::from(OsStr::from_bytes(b"/tmp/bad_\xfe_out.ppm"));

        let action = parse_args_os([
            OsString::from("binary-visualizer"),
            raw_out_arg,
            raw_in.clone(),
        ])
        .unwrap();
        let CliAction::Run(cfg) = action else {
            panic!("expected Run");
        };
        assert_eq!(cfg.input, Some(PathBuf::from(raw_in)));
        assert_eq!(cfg.output, Some(expected_out));
    }
}
