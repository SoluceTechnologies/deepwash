use std::fs;
use std::path::Path;

use crate::sources::{find_repository, list_files};

const START_OF_A_SCRIPT: &str = "#!";

fn find_end_of_raw_text(source: &str) -> Option<usize> {
    let marks = source.strip_prefix('r')?;
    let count = marks.len() - marks.trim_start_matches('#').len();
    let text = marks[count..].strip_prefix('"')?;
    let end = format!("\"{}", "#".repeat(count));
    let length = text.find(&end)?;
    Some(1 + count + 1 + length + end.len())
}

fn find_end_of_text(source: &str) -> Option<usize> {
    let mut is_escaped = false;
    for (position, letter) in source.char_indices().skip(1) {
        match letter {
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            '"' => return Some(position + 1),
            _ => {}
        }
    }
    None
}

fn find_end_of_letter(source: &str) -> Option<usize> {
    let inside = source.strip_prefix('\'')?;
    let length = if inside.starts_with('\\') {
        2 + inside.get(2..)?.find('\'')?
    } else {
        inside.chars().next()?.len_utf8()
    };
    inside[length..].starts_with('\'').then_some(length + 2)
}

fn find_comment(source: &str) -> Option<usize> {
    let mut position = 0;
    let mut is_inside_a_name = false;
    while let Some(letter) = source[position..].chars().next() {
        let rest = &source[position..];
        if rest.starts_with("//") || rest.starts_with("/*") {
            return Some(source[..position].lines().count().max(1));
        }
        let end = match letter {
            '"' => find_end_of_text(rest),
            '\'' => find_end_of_letter(rest),
            'r' if !is_inside_a_name => find_end_of_raw_text(rest),
            _ => None,
        };
        is_inside_a_name = letter.is_alphanumeric() || letter == '_';
        position += end.unwrap_or(letter.len_utf8());
    }
    None
}

fn find_comment_after_a_hash(source: &str) -> Option<usize> {
    let mut lines = source.lines();
    let is_comment = |line: &str| line.starts_with('#') && !line.starts_with(START_OF_A_SCRIPT);
    let index = lines.position(|line| is_comment(line.trim_start()))?;
    Some(index + 1)
}

fn find_comment_in(file: &Path, source: &str) -> Option<usize> {
    match file.extension()?.to_str()? {
        "rs" => find_comment(source),
        "toml" | "sh" => find_comment_after_a_hash(source),
        _ => None,
    }
}

#[test]
fn no_source_manifest_or_script_has_a_comment() {
    let repository = find_repository();
    let mut searched = 0;
    for file in list_files(&repository) {
        let Ok(source) = fs::read_to_string(&file) else {
            continue;
        };
        let line = find_comment_in(&file, &source);
        assert_eq!(line, None, "a comment in {}", file.display());
        searched += 1;
    }
    assert!(searched > 400, "{searched}");
}

#[test]
fn every_form_of_comment_is_found() {
    for source in [
        "let a = 1; // why",
        "/// about",
        "//! about",
        "a /* b */ c",
        "let a = \"text\"; // why",
        "let a = '\"'; // why",
        "let a = '\\''; // why",
        "let a = r#\"a \" b\"#; // why",
        "fn a<'b>(c: &'b str) {} // why",
    ] {
        assert_eq!(find_comment(source), Some(1), "{source}");
    }
    assert_eq!(find_comment("let a = 1;\nlet b = 2; // why"), Some(2));
    assert_eq!(find_comment_after_a_hash("a = 1\n  # why"), Some(2));
}

#[test]
fn a_text_that_looks_like_a_comment_is_not_one() {
    for source in [
        "let a = \"https://example.org\";",
        "let a = \"a \\\" // b\";",
        "let a = r\"c:\\\"; let b = \"/*\";",
        "let a = r#\"{\"b\": \"packages/*\"}\"#;",
        "let a = b'/'; let c = '/';",
        "let a = b\"//\";",
    ] {
        assert_eq!(find_comment(source), None, "{source}");
    }
    assert_eq!(find_comment_after_a_hash("#!/bin/sh\nb = \"#\""), None);
}
