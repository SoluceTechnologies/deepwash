use std::path::{Path, PathBuf};

use crate::installer::add_installer;
use crate::support::{MadeUpHome, create_file};

const TOOLS: [&[&str]; 4] = [
    &["clean"],
    &["docker"],
    &["purge"],
    &["installer", "--permanent"],
];

fn fill(home: &MadeUpHome) {
    home.create_project("app");
    home.create_cache();
    home.create_costly_cache();
    add_installer(home, "editor.deb");
    for folder in [vec!["Downloads"], vec![".own", "cache"], vec!["Projects"]] {
        let project = home.locate(&folder).join("unpacked");
        create_file(&project.join("Cargo.toml"), 200, 10);
        create_file(&project.join("target").join("debug").join("app"), 200, 100);
        create_file(&project.join("target").join("setup.deb"), 200, 20_000);
    }
}

fn list_paths(home: &MadeUpHome, command: &[&str]) -> Vec<PathBuf> {
    let (code, document) = home.run_json(command);
    let items = document["items"].as_array().unwrap();
    assert!(code == 0 || command == ["docker"], "{document}");
    let paths = items.iter().filter_map(|item| item["path"].as_str());
    paths.map(PathBuf::from).collect()
}

fn overlap(one: &Path, other: &Path) -> bool {
    one.starts_with(other) || other.starts_with(one)
}

#[test]
fn no_tool_offers_what_another_offers() {
    let home = MadeUpHome::new();
    fill(&home);
    let offers = TOOLS.map(|command| (command[0], list_paths(&home, command)));
    for (tool, paths) in &offers {
        let holds_paths = *tool != "docker" && (*tool != "installer" || cfg!(debug_assertions));
        assert_eq!(!paths.is_empty(), holds_paths, "{tool}");
        let others = offers.iter().filter(|(other, _)| other != tool);
        for (other, others) in others {
            for path in paths {
                let shared = others.iter().find(|other| overlap(path, other));
                assert_eq!(shared, None, "{tool} and {other}: {}", path.display());
            }
        }
    }
}
