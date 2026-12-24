use super::{clean_text, escape_for_shells, escape_text, hide_credentials};
use std::ffi::OsStr;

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
    for character in ('\u{202A}'..='\u{202E}').chain('\u{2066}'..='\u{2069}') {
        let name = format!("a{character}b");
        assert_eq!(clean_text(OsStr::new(&name)), "a\u{FFFD}b", "{character:?}");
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

#[test]
fn escaped_names_stay_distinct_and_readable() {
    assert_eq!(escape_text(OsStr::new("/été/名/a b")), "/été/名/a b");
    assert_eq!(escape_text(OsStr::new("a\nb")), "a%0Ab");
    assert_eq!(escape_text(OsStr::new("a%0Ab")), "a%250Ab");
    assert_eq!(escape_text(OsStr::new("a\u{202E}b")), "a%E2%80%AEb");
    assert_eq!(escape_text(OsStr::new("a\u{FFFD}b")), "a\u{FFFD}b");
}

#[cfg(unix)]
#[test]
fn escaped_invalid_unicode_stays_distinct() {
    use std::os::unix::ffi::OsStrExt;
    assert_eq!(escape_text(OsStr::from_bytes(b"a\xffb")), "a%FFb");
    assert_eq!(escape_text(OsStr::from_bytes(b"a\xfeb")), "a%FEb");
}

#[test]
fn only_characters_that_every_shell_leaves_alone_are_kept() {
    let plain = "abcXYZ019-_.:/";
    assert_eq!(escape_for_shells(plain), plain);
    assert_eq!(
        escape_for_shells("a b,c$d%e@f+g"),
        "a+20b+2Cc+24d+25e+40f+2Bg"
    );
    assert_eq!(escape_for_shells("é\u{202E}"), "+C3+A9+E2+80+AE");
}

#[test]
fn what_stands_before_the_server_of_an_address_is_hidden() {
    for (text, shown) in [
        ("tcp://me:secret@server:1", "tcp://***@server:1"),
        ("ssh://me@server", "ssh://***@server"),
        ("tcp://me:se@cr/et@server", "tcp://***@server"),
        ("me:secret@server", "***@server"),
        ("--host=me:secret@server", "--host=***@server"),
        ("--host=tcp://me:secret@server", "--host=tcp://***@server"),
        (
            "argument 'me:secret@server' found",
            "argument '***@server' found",
        ),
        ("tcp://server:1", "tcp://server:1"),
        ("/home/me/@scope", "/home/me/@scope"),
        ("", ""),
    ] {
        assert_eq!(hide_credentials(text), shown);
    }
}
