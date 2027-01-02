use super::write_for_the_clipboard;

#[test]
fn a_path_reaches_the_clipboard_of_the_terminal_in_its_own_sequence() {
    for (text, expected) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("/home/Zoé/a b", "L2hvbWUvWm/DqS9hIGI="),
    ] {
        let written = write_for_the_clipboard(text);
        assert_eq!(written, format!("\u{1b}]52;c;{expected}\u{7}"));
    }
}
