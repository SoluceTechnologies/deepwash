use super::parse_size;
use crate::units::ParseSizeError;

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
        "", "  ", "abc", "1X", "G", "1 G", "1Ko", "-1", "-2G", "inf", "NaN", "infG", "nanK", "1é",
    ] {
        assert!(parse_size(text).is_err(), "{text:?}");
    }
}

#[test]
fn parse_size_rejects_a_trailing_point() {
    assert_eq!(
        parse_size("5."),
        Err(ParseSizeError::TrailingPoint { text: "5.".into() })
    );
}

#[test]
fn parse_size_says_why_it_rejects() {
    let text = |text: &str| text.to_string();
    for (input, error) in [
        ("1X", ParseSizeError::NotANumber { text: text("1X") }),
        ("-2G", ParseSizeError::Negative { text: text("-2G") }),
        ("inf", ParseSizeError::NotFinite { text: text("inf") }),
    ] {
        assert_eq!(parse_size(input), Err(error));
    }
}

#[test]
fn every_parse_size_error_quotes_the_cleaned_text() {
    for (input, message) in [
        (" 1\x1bX ", "invalid size '1\u{FFFD}X'"),
        ("5.", "invalid size '5.'"),
        ("-2G", "invalid size '-2G'"),
        ("inf", "invalid size 'inf'"),
    ] {
        assert_eq!(parse_size(input).unwrap_err().to_string(), message);
    }
}
