use std::fs;

use super::sources::{find_repository, list_shipped_sources};

const WORDS_THAT_DESTROY_CONTENTS: [&str; 10] = [
    "fs::write",
    "fs::copy",
    "File::create",
    ".truncate(true)",
    "OFlags::TRUNC",
    "O_TRUNC",
    "TRUNCATE_EXISTING",
    "CREATE_ALWAYS",
    "DELETE_ON_CLOSE",
    "FILE_SUPERSEDE",
];

fn find_dangerous_words(source: &str) -> Vec<&'static str> {
    let ends_there =
        |rest: &str| !rest.starts_with(|next: char| next.is_alphanumeric() || next == '_');
    let is_used = |word: &&str| {
        let mut places = source.match_indices(*word);
        places.any(|(place, _)| ends_there(&source[place + word.len()..]))
    };
    let words = WORDS_THAT_DESTROY_CONTENTS.into_iter();
    words.filter(is_used).collect()
}

#[test]
fn a_call_that_destroys_contents_is_found_and_a_harmless_one_is_not() {
    for source in [
        "fs::write(path, text)?;",
        "use std::fs::write;",
        "let file = File::create(path)?;",
        "options.write(true).truncate(true).open(path)",
        ".custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)",
    ] {
        assert_eq!(find_dangerous_words(source).len(), 1, "{source}");
    }
    for source in [
        "File::create_new(path)?;",
        "options.write(true).create(true).truncate(false).open(path)",
        "lines.truncate(most);",
    ] {
        assert_eq!(find_dangerous_words(source), [""; 0], "{source}");
    }
}

#[test]
fn only_exec_destroys_the_contents_of_a_file() {
    let exec = find_repository().join("crates/deepwash-core/src/exec");
    let sources = list_shipped_sources().into_iter();
    let others = sources.filter(|path| !path.starts_with(&exec));
    let found: Vec<String> = others
        .filter_map(|path| {
            let words = find_dangerous_words(&fs::read_to_string(&path).unwrap());
            (!words.is_empty()).then(|| format!("{}: {words:?}", path.display()))
        })
        .collect();
    assert!(
        found.is_empty(),
        "write these files through exec/own_files: {found:#?}"
    );
}
