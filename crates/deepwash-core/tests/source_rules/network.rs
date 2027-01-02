use std::fs;

use super::sources::{find_repository, list_shipped_sources};

const CORE: &str = "crates/deepwash-core/src";
const WAYS_TO_THE_NETWORK: [(&str, &[&str]); 5] = [
    ("api.github.com", &["update/addresses.rs"]),
    (
        "NEWEST_VERSIONS",
        &[
            "update/addresses.rs",
            "update/mod.rs",
            "exec/probe/newest_version.rs",
        ],
    ),
    ("Program::Curl", &["exec/probe/newest_version.rs"]),
    (
        "\"curl",
        &["exec/probe/newest_version.rs", "exec/probe/program.rs"],
    ),
    ("TcpStream", &[]),
];
const QUESTION: &str = "ask_for_the_newest_version";
const WHO_MAY_ASK: [&str; 4] = [
    "crates/deepwash-core/src/exec/mod.rs",
    "crates/deepwash-core/src/exec/probe/mod.rs",
    "crates/deepwash-core/src/exec/probe/newest_version.rs",
    "crates/deepwash/src/commands/update.rs",
];

fn list_sources_with(word: &str) -> Vec<String> {
    let repository = find_repository();
    let sources = list_shipped_sources().into_iter();
    let holders = sources.filter(|path| fs::read_to_string(path).unwrap().contains(word));
    let names = holders.map(|path| {
        let name = path.strip_prefix(&repository).unwrap();
        name.to_string_lossy().replace('\\', "/")
    });
    names.collect()
}

#[test]
fn only_the_update_command_uses_the_network() {
    for (word, places) in WAYS_TO_THE_NETWORK {
        let places: Vec<String> = places
            .iter()
            .map(|place| format!("{CORE}/{place}"))
            .collect();
        for source in list_sources_with(word) {
            assert!(places.contains(&source), "{source} holds {word}");
        }
    }
    let askers = list_sources_with(QUESTION);
    assert!(askers.len() == WHO_MAY_ASK.len(), "{askers:?}");
    for source in askers {
        assert!(WHO_MAY_ASK.contains(&source.as_str()), "{source}");
    }
}
