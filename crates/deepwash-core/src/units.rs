//! Sizes as text, in powers of 1000.

use crate::model::Size;
use crate::sanitize::clean_text;

/// Reads `1024`, `500M` or `2.5g`. Suffixes are K, M, G and T.
pub fn parse_size(s: &str) -> Result<u64, String> {
    let s = s.trim();
    let invalid = || format!("invalid size '{}'", clean_text(s.as_ref()));
    let (number, factor) = match s.chars().last().map(|c| c.to_ascii_uppercase()) {
        Some('K') => (&s[..s.len() - 1], 1e3),
        Some('M') => (&s[..s.len() - 1], 1e6),
        Some('G') => (&s[..s.len() - 1], 1e9),
        Some('T') => (&s[..s.len() - 1], 1e12),
        _ => (s, 1.0),
    };
    let value: f64 = number.parse().map_err(|_| invalid())?;
    if !value.is_finite() || value < 0.0 {
        return Err(invalid());
    }
    // The cast saturates, so a huge size stays huge.
    Ok((value * factor) as u64)
}

/// `1.5 GB`, with `≥` for a partial size and `~` for an estimate.
pub fn format_size(size: Size) -> String {
    match size {
        Size::Exact(bytes) => format_bytes(bytes),
        Size::AtLeast(bytes) => format!("≥ {}", format_bytes(bytes)),
        Size::Estimated(bytes) => format!("~{}", format_bytes(bytes)),
        Size::Unknown => "unknown".to_string(),
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    // 999.5 and above would round to 1000 of the smaller unit.
    while value >= 999.5 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    let decimals = if value >= 100.0 { 0 } else { 1 };
    let number = format!("{value:.decimals$}");
    let number = number.strip_suffix(".0").unwrap_or(&number);
    format!("{number} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_size_shows_certainty() {
        assert_eq!(format_size(Size::Exact(999_999)), "1 MB");
        assert_eq!(format_size(Size::AtLeast(1_500_000_000)), "≥ 1.5 GB");
        assert_eq!(format_size(Size::Estimated(2_000)), "~2 KB");
        assert_eq!(format_size(Size::Unknown), "unknown");
    }

    #[test]
    fn format_size_picks_the_unit_after_rounding() {
        for (bytes, text) in [
            (0, "0 B"),
            (7, "7 B"),
            (999, "999 B"),
            (1_000, "1 KB"),
            (99_960, "100 KB"),
            (512_000, "512 KB"),
            (999_499, "999 KB"),
            (999_500, "1 MB"),
            (840_000_000, "840 MB"),
            (999_999_999, "1 GB"),
            (1_500_000_000_000_000, "1500 TB"),
        ] {
            assert_eq!(format_size(Size::Exact(bytes)), text, "{bytes}");
        }
    }

    #[test]
    fn parse_size_accepts_bytes_and_suffixes() {
        for (text, bytes) in [
            ("1024", 1024),
            ("1K", 1_000),
            ("500M", 500_000_000),
            ("1G", 1_000_000_000),
            ("1g", 1_000_000_000),
            ("2.5g", 2_500_000_000),
            ("2T", 2_000_000_000_000),
            (" 1K ", 1_000),
        ] {
            assert_eq!(parse_size(text), Ok(bytes), "{text:?}");
        }
    }

    #[test]
    fn parse_size_rejects_garbage() {
        for text in [
            "", "  ", "abc", "1X", "G", "1 G", "1Ko", "-1", "-2G", "inf", "NaN", "infG", "nanK",
            "1é",
        ] {
            assert!(parse_size(text).is_err(), "{text:?}");
        }
    }
}
