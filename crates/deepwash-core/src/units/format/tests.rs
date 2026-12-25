use super::format_size;
use crate::model::Size;

#[test]
fn format_size_shows_certainty() {
    assert_eq!(format_size(Size::Exact(999_999)), "1 MB");
    assert_eq!(format_size(Size::AtLeast(1_500_000_000)), "≥ 1.5 GB");
    assert_eq!(format_size(Size::Estimated(2_000)), "~2 KB");
    assert_eq!(format_size(Size::Unknown), "unknown");
    assert_eq!(format_size(Size::AtLeast(0)), "unknown");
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
