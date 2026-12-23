use super::parse_size;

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
    assert!(parse_size("5.").is_err());
}
