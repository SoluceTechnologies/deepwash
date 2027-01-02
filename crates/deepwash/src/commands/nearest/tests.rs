use super::{count_changes, find_nearest};

const NAMES: [&str; 6] = [
    "chrome-cache",
    "npm-cache",
    "playwright-browsers",
    "pnpm-cache",
    "slack-cache",
    "vscode-cache",
];

#[test]
fn a_part_of_a_name_and_a_misspelled_name_are_found() {
    for (wanted, expected) in [
        ("chrome", &["chrome-cache"][..]),
        ("NPM", &["npm-cache", "pnpm-cache"]),
        ("slak-cache", &["slack-cache"]),
        ("playwrihgt-browser", &["playwright-browsers"]),
        ("zzz", &[]),
        ("", &[]),
    ] {
        let found = find_nearest(wanted, NAMES.into_iter());
        assert_eq!(
            found[..expected.len().min(found.len())],
            *expected,
            "{wanted}"
        );
        assert_eq!(found.is_empty(), expected.is_empty(), "{wanted}");
    }
    let long = "a".repeat(100_000);
    assert!(find_nearest(&long, NAMES.into_iter()).is_empty());
}

#[test]
fn changes_are_counted() {
    for (from, to, expected) in [
        ("", "", 0),
        ("", "abc", 3),
        ("abc", "", 3),
        ("abc", "abc", 0),
        ("abc", "axc", 1),
        ("kitten", "sitting", 3),
    ] {
        assert_eq!(count_changes(from, to), expected, "{from} {to}");
    }
}
