use std::fs;
use std::path::Path;

use toml_edit::{DocumentMut, Item, TableLike};

use super::sources::{find_repository, list_files};

const WORDS_THAT_LIFT_LINTS: [&str; 5] = [
    "CLIPPY_CONF_DIR",
    "cap-lints",
    "-A clippy",
    "--allow clippy",
    "rustflags",
];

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
        "Cargo.toml" => find_objection_to_a_manifest(&text.parse().unwrap()),
        "config" | "config.toml" if is_in(".cargo") => find_a_lifting_word(text),
        _ if is_in(".github/workflows") => find_a_lifting_word(text),
        _ => None,
    }
}

fn find_a_lifting_word(text: &str) -> Option<String> {
    let mut words = WORDS_THAT_LIFT_LINTS.into_iter();
    let word = words.find(|word| text.contains(word))?;
    Some(format!("'{word}' can lift a lint"))
}

fn find_objection_to_a_manifest(manifest: &DocumentMut) -> Option<String> {
    let find = |names: &[&str]| find_item(manifest.as_table(), names);
    let objections = [
        (&["lints"][..], "it can lift a lint"),
        (&["workspace", "lints"], "it can lift a lint"),
        (&["package", "build"], "it adds a build script"),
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
        ("crates/a/Cargo.toml", "lints.workspace = true".into()),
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
        ("crates/a/.cargo/config", "[build]\nrustflags = []".into()),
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
