use std::fs;
use std::path::Path;

use super::sources::{find_repository, list_shipped_sources};

const LIST_OF_RULE_FILES: &str = "crates/deepwash-core/src/rules/files.rs";
const RULES_FOLDER: &str = "\"../../rules/";
const WORDS_THAT_EMBED: [&str; 2] = ["include_str", "include_bytes"];

fn embeds_something_else(path: &Path, source: &str) -> bool {
    let compact: String = source.split_whitespace().collect();
    WORDS_THAT_EMBED.iter().any(|word| {
        let mut uses = compact.split(word).skip(1);
        uses.any(|after| path != Path::new(LIST_OF_RULE_FILES) || !names_a_rule_file(after))
    })
}

fn names_a_rule_file(after: &str) -> bool {
    let Some(name) = after
        .strip_prefix("!(")
        .and_then(|name| name.strip_prefix(RULES_FOLDER))
        .and_then(|name| name.split('"').next())
    else {
        return false;
    };
    name.ends_with(".toml") && !name.contains("..") && !name.contains('\\')
}

#[test]
fn only_the_rule_files_are_embedded() {
    let list = Path::new(LIST_OF_RULE_FILES);
    let good = "(\"a\", include_str!(\n    \"../../rules/dev/javascript.toml\",\n))";
    assert!(!embeds_something_else(list, good));
    assert!(embeds_something_else(Path::new("crates/a/src/b.rs"), good));
    for source in [
        "include_str!(\"../../rules/dev/code.rs\")",
        "include_str!(\"../../tests/rules/a.toml\")",
        "include_str!(\"../../rules/../Cargo.toml\")",
        "include_str!(concat!(\"../../rules/a\", \".toml\"))",
        "include_bytes!(\"../../rules/a.bin\")",
        "use std::include_str as read;",
    ] {
        let both = format!("{good}\n{source}");
        assert!(embeds_something_else(list, &both), "{source}");
    }
}

#[test]
fn the_sources_embed_nothing_but_rule_files() {
    let repository = find_repository();
    let sources = list_shipped_sources().into_iter();
    let found: Vec<_> = sources
        .filter(|source| {
            let path = source.strip_prefix(&repository).unwrap();
            embeds_something_else(path, &fs::read_to_string(source).unwrap())
        })
        .collect();
    assert!(found.is_empty(), "{found:#?}");
}
