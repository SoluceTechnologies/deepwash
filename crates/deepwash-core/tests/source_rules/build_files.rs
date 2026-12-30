use std::fs;
use std::path::Path;

use toml_edit::{DocumentMut, Item, TableLike};

use super::sources::{find_repository, list_files};

const FLAGS_THAT_WEAKEN_EVERY_LEVEL: [&str; 2] = ["--cap-lints", "--force-warn"];
const SEPARATORS_OF_FLAGS: &str = "\"'=,[]";

fn find_objection(path: &Path, text: &str) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let is_in = |folder: &str| path.parent().is_some_and(|parent| parent.ends_with(folder));
    let is_at_the_top = path.components().count() == 1;
    match name {
        "build.rs" if !path.components().any(|part| part.as_os_str() == "src") => {
            Some("a build script runs programs and writes files before any lint".into())
        }
        "clippy.toml" if !is_at_the_top => Some("it hides the list of banned calls".into()),
        ".clippy.toml" => Some("it hides the list of banned calls".into()),
        "Cargo.toml" if text.replace('\'', "\"").contains("\"allow\"") => {
            Some("it allows a lint. Lift it in the source, with a reason".into())
        }
        "Cargo.toml" => find_objection_to_a_manifest(&text.parse().unwrap()),
        "config" | "config.toml" if is_in(".cargo") => find_a_lifting_flag(text),
        _ if is_in(".github/workflows") => find_a_lifting_flag(text),
        _ => None,
    }
}

fn find_a_lifting_flag(text: &str) -> Option<String> {
    let lines = text
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'));
    let text = lines.collect::<Vec<_>>().join("\n").replace("\\x1f", " ");
    if text.to_lowercase().contains("clippy_conf_dir") {
        return Some("CLIPPY_CONF_DIR hides the list of banned calls".into());
    }
    let ends_a_word = |letter: char| letter.is_whitespace() || SEPARATORS_OF_FLAGS.contains(letter);
    let words: Vec<&str> = text
        .split(ends_a_word)
        .filter(|word| !word.is_empty())
        .collect();
    let next_words = words.iter().skip(1).copied().chain([""]);
    let mut pairs = words.iter().zip(next_words);
    let (word, _) = pairs.find(|(word, next)| {
        let value = word.strip_prefix("--allow").or(word.strip_prefix("-A"));
        let value = value.map(|value| if value.is_empty() { next } else { value });
        let lifts_the_ban =
            |value: &str| value.starts_with("warnings") || value.starts_with("clippy");
        FLAGS_THAT_WEAKEN_EVERY_LEVEL.contains(word) || value.is_some_and(lifts_the_ban)
    })?;
    Some(format!("'{word}' lifts the lints that keep the ban"))
}

fn find_objection_to_a_manifest(manifest: &DocumentMut) -> Option<String> {
    let find = |names: &[&str]| find_item(manifest.as_table(), names);
    let objections = [
        (&["package", "build"][..], "it adds a build script"),
        (&["build-dependencies"], "only a build script needs them"),
        (&["lib", "path"], "it moves the sources"),
    ];
    let mut objections = objections.into_iter();
    let objection = objections.find(|(names, _)| find(names).is_some());
    if let Some((names, reason)) = objection {
        return Some(format!("[{}]: {reason}", names.join(".")));
    }
    let programs = find(&["bin"]).and_then(Item::as_array_of_tables);
    let mut programs = programs.into_iter().flatten();
    let is_moved = programs.any(|program| program.contains_key("path"));
    is_moved.then(|| "[[bin]]: it moves the sources".into())
}

fn find_item<'manifest>(
    table: &'manifest dyn TableLike,
    names: &[&str],
) -> Option<&'manifest Item> {
    let (first, rest) = names.split_first()?;
    let item = table.get(first)?;
    if rest.is_empty() {
        return Some(item);
    }
    find_item(item.as_table_like()?, rest)
}

#[test]
fn nothing_lifts_a_lint_or_runs_before_the_lints() {
    let repository = find_repository();
    let files = list_files(&repository).into_iter();
    let mut manifests = 0;
    let objections: Vec<String> = files
        .filter_map(|path| {
            let text = fs::read(&path).unwrap_or_default();
            let path = path.strip_prefix(&repository).unwrap();
            manifests += usize::from(path.ends_with("Cargo.toml"));
            let objection = find_objection(path, &String::from_utf8_lossy(&text))?;
            Some(format!("{}: {objection}", path.display()))
        })
        .collect();
    assert!(manifests >= 5, "{manifests}");
    assert!(objections.is_empty(), "{objections:#?}");
}

#[test]
fn every_way_to_lift_the_ban_by_accident_is_refused() {
    let bans = "disallowed_methods = \"allow\"";
    for (path, text) in [
        ("Cargo.toml", format!("[workspace.lints.clippy]\n{bans}")),
        ("crates/a/Cargo.toml", format!("[lints.clippy]\n{bans}")),
        (
            "crates/a/Cargo.toml",
            "[package]\nbuild = \"make.rs\"".into(),
        ),
        (
            "crates/a/Cargo.toml",
            "[build-dependencies]\ncc = \"1\"".into(),
        ),
        ("crates/a/Cargo.toml", "[lib]\npath = \"other.rs\"".into()),
        (
            "crates/a/Cargo.toml",
            "[[bin]]\nname = \"a\"\npath = \"b.rs\"".into(),
        ),
        ("crates/a/build.rs", String::new()),
        ("crates/a/clippy.toml", String::new()),
        (".clippy.toml", String::new()),
        (
            ".cargo/config.toml",
            "build.rustflags = [\"-Aclippy::all\"]".into(),
        ),
        (
            "crates/a/.cargo/config",
            "[build]\nrustflags = [\"-Awarnings\"]".into(),
        ),
        (
            ".github/workflows/ci.yml",
            "run: cargo clippy -- -A clippy::all".into(),
        ),
    ] {
        assert!(
            find_objection(Path::new(path), &text).is_some(),
            "{path}: {text}"
        );
    }
    for (path, text) in [
        ("clippy.toml", ""),
        ("crates/a/src/plan/build.rs", ""),
        (
            "crates/a/Cargo.toml",
            "[package]\nname = \"a\"\n[[bin]]\nname = \"a\"",
        ),
        (".cargo/config.toml", "[term]\nverbose = true"),
        (
            ".github/workflows/ci.yml",
            "run: cargo clippy -- -D warnings",
        ),
    ] {
        assert_eq!(find_objection(Path::new(path), text), None, "{path}");
    }
}

#[test]
fn every_spelling_that_allows_a_lint_is_refused_and_other_flags_are_not() {
    let find = |path: &str, text: &str| find_objection(Path::new(path), text);
    let workflow = ".github/workflows/ci.yml";
    for text in [
        "RUSTFLAGS: \"-Aclippy::disallowed_methods\"",
        "RUSTFLAGS: -Awarnings",
        "RUSTFLAGS: >-\n  -C target-feature=+crt-static\n  -A  warnings",
        "CARGO_ENCODED_RUSTFLAGS: \"-Cdebuginfo=0\\x1f-Aclippy::all\"",
        "run: cargo clippy -- -Aclippy::all",
        "run: cargo clippy -- --allow=clippy::all",
        "run: cargo clippy -- --allow  clippy::all",
        "run: cargo clippy -- -A warnings",
        "RUSTFLAGS: --cap-lints=allow",
        "RUSTFLAGS: --force-warn=clippy::disallowed_methods",
        "run: cargo clippy -- --force-warn clippy::all",
        "clippy_conf_dir: elsewhere",
    ] {
        assert!(find(workflow, text).is_some(), "{text}");
    }
    for text in [
        "alias.lint = \"clippy -- -Aclippy::all\"",
        "[build]\nrustflags = [\"-A\", \"clippy::all\"]",
        "[env]\nCLIPPY_CONF_DIR = \"elsewhere\"",
    ] {
        assert!(find(".cargo/config.toml", text).is_some(), "{text}");
    }
    for text in [
        "RUSTFLAGS: ${{ matrix.system != 'macos' && '-C target-feature=+crt-static' || '' }}",
        "# never add -A warnings here",
        "run: cp -a one two && git log --all",
        "run: git add -A",
    ] {
        assert_eq!(find(workflow, text), None, "{text}");
    }
    let quicker = "[build]\nrustflags = [\"-C\", \"link-arg=-fuse-ld=mold\"]";
    assert_eq!(find(".cargo/config.toml", quicker), None);
}

#[test]
fn stricter_lints_in_a_manifest_are_accepted() {
    let find = |text: &str| find_objection(Path::new("crates/a/Cargo.toml"), text);
    assert_eq!(find("[lints.rust]\nunsafe_code = \"forbid\""), None);
    assert_eq!(find("[lints.clippy]\ndisallowed_methods = \"deny\""), None);
    assert_eq!(find("[lints]\nworkspace = true"), None);
    let nested = "[lints.clippy]\nall = { level = \"allow\", priority = -1 }";
    assert!(find(nested).is_some());
}
