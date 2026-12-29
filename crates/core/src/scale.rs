use std::error::Error;
use std::fmt;
use std::str::FromStr;

/// Tone-mapping curve applied when mapping raw frequency counts to brightness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum Scale {
    #[default]
    Log = 0,
    Sqrt = 1,
    Linear = 2,
}

impl Scale {
    /// Canonical lowercase name matching CLI and HTML labels.
    pub const fn as_str(self) -> &'static str {
        match self {
            Scale::Log => "log",
            Scale::Sqrt => "sqrt",
            Scale::Linear => "linear",
        }
    }
}

/// Error returned when converting an invalid numeric code or string into [`Scale`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseScaleError {
    message: String,
}

impl ParseScaleError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for ParseScaleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for ParseScaleError {}

impl TryFrom<u8> for Scale {
    type Error = ParseScaleError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Scale::Log),
            1 => Ok(Scale::Sqrt),
            2 => Ok(Scale::Linear),
            other => Err(ParseScaleError::new(format!(
                "invalid scale code {other}: expected 0 (log), 1 (sqrt), or 2 (linear)"
            ))),
        }
    }
}

impl From<Scale> for u8 {
    fn from(scale: Scale) -> Self {
        scale as u8
    }
}

impl FromStr for Scale {
    type Err = ParseScaleError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.eq_ignore_ascii_case("log") {
            Ok(Scale::Log)
        } else if s.eq_ignore_ascii_case("sqrt") {
            Ok(Scale::Sqrt)
        } else if s.eq_ignore_ascii_case("linear") {
            Ok(Scale::Linear)
        } else {
            Err(ParseScaleError::new(format!(
                "invalid scale '{s}': expected 'log', 'sqrt', or 'linear'"
            )))
        }
    }
}

impl fmt::Display for Scale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Convert a frequency count to a grayscale 0-255 brightness value using the
/// requested tone-mapping curve.
///
/// Zero counts (or zero `max_value`) always map to `0`. Any non-zero count is
/// clamped to `[1, 255]` so the faintest non-zero entry remains visible.
pub fn brightness(value: u64, max_value: u64, scale: Scale) -> u8 {
    if value == 0 || max_value == 0 {
        return 0;
    }

    let ratio = match scale {
        Scale::Log => (value as f64).ln_1p() / (max_value as f64).ln_1p(),
        Scale::Sqrt => (value as f64 / max_value as f64).sqrt(),
        Scale::Linear => value as f64 / max_value as f64,
    };

    let ratio = ratio.clamp(0.0, 1.0);
    let scaled = ratio * 255.0;
    // Match Python's round-half-to-even and ensure non-zero values stay visible (min 1).
    (scaled.round_ties_even() as u8).max(1)
}
