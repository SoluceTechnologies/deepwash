//! Makes names from the disk or an engine safe to show.

use std::ffi::OsStr;

/// Replaces control characters and Unicode direction overrides and isolates
/// with U+FFFD. Invalid Unicode is replaced too.
pub fn clean_text(s: &OsStr) -> String {
    s.to_string_lossy()
        .chars()
        .map(|c| match c {
            '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' => char::REPLACEMENT_CHARACTER,
            c if c.is_control() => char::REPLACEMENT_CHARACTER,
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_characters_are_replaced() {
        assert_eq!(
            clean_text(OsStr::new("a\x1b[31mb\n")),
            "a\u{FFFD}[31mb\u{FFFD}"
        );
        assert_eq!(
            clean_text(OsStr::new("\0\x7f\u{9b}")),
            "\u{FFFD}\u{FFFD}\u{FFFD}"
        );
        assert_eq!(clean_text(OsStr::new("été 名")), "été 名");
    }

    #[test]
    fn direction_overrides_and_isolates_are_replaced() {
        for c in ('\u{202A}'..='\u{202E}').chain('\u{2066}'..='\u{2069}') {
            let name = format!("a{c}b");
            assert_eq!(clean_text(OsStr::new(&name)), "a\u{FFFD}b", "{c:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn invalid_unicode_does_not_panic() {
        use std::os::unix::ffi::OsStrExt;
        assert_eq!(clean_text(OsStr::from_bytes(b"a\xffb")), "a\u{FFFD}b");
    }

    #[cfg(windows)]
    #[test]
    fn invalid_unicode_does_not_panic() {
        use std::os::windows::ffi::OsStringExt;
        let name = std::ffi::OsString::from_wide(&[0x61, 0xD800, 0x62]);
        assert_eq!(clean_text(&name), "a\u{FFFD}b");
    }
}
