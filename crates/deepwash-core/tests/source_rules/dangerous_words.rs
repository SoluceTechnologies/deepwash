use std::fs;

use super::sources::{find_repository, list_shipped_sources};

const NAMES_THAT_DESTROY_CONTENTS: [&str; 2] = ["write", "copy"];
const WORDS_THAT_DESTROY_CONTENTS: [&str; 14] = [
    "fs::write",
    "fs::copy",
    "fs::*",
    "fs as",
    "fs::{self as",
    "File as",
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
    let is_part_of_a_name = |letter: char| letter.is_alphanumeric() || letter == '_';
    let is_used = |word: &&str| {
        let mut places = source.match_indices(*word);
        places.any(|(place, _)| {
            let (before, after) = (&source[..place], &source[place + word.len()..]);
            let is_a_whole_name = word.starts_with("fs") || word.starts_with("File");
            let begins_inside = is_a_whole_name && before.ends_with(is_part_of_a_name);
            let ends_inside = after.starts_with(is_part_of_a_name);
            !begins_inside && !ends_inside
        })
    };
    let words = WORDS_THAT_DESTROY_CONTENTS.into_iter();
    let imported = NAMES_THAT_DESTROY_CONTENTS.into_iter();
    let imported = imported.filter(|name| is_imported_in_a_group(source, name));
    words.filter(is_used).chain(imported).collect()
}

fn is_imported_in_a_group(source: &str, name: &str) -> bool {
    let mut groups = source.split("fs::{").skip(1);
    groups.any(|group| {
        let names = group.split('}').next().unwrap_or_default();
        let mut names = names.split(|letter: char| !letter.is_alphanumeric() && letter != '_');
        names.any(|imported| imported == name)
    })
}

#[test]
fn a_call_that_destroys_contents_is_found_and_a_harmless_one_is_not() {
    for source in [
        "fs::write(path, text)?;",
        "use std::fs::write;",
        "use std::fs::{self, write};",
        "use std::fs::{copy, File};",
        "use std::{\n    fs::{\n        self,\n        write as put,\n    },\n    io,\n};",
        "use std::fs::*;",
        "use std::fs as files;",
        "use std::{fs as files, io};",
        "use std::fs::{self as files, File};",
        "use std::fs::{File as Handle, OpenOptions};",
        "let file = File::create(path)?;",
        "options.write(true).truncate(true).open(path)",
        ".custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)",
    ] {
        assert_eq!(find_dangerous_words(source).len(), 1, "{source}");
    }
    for source in [
        "File::create_new(path)?;",
        "use std::fs::{self, File, OpenOptions};\nfn write() {}",
        "use std::io::{self, Write};",
        "options.write(true).create(true).truncate(false).open(path)",
        "lines.truncate(most);",
        "let count = defs as usize;",
        "MyFile::create(path)?;",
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
