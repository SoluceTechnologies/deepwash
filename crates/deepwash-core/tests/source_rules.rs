//! Only `exec` may delete or start processes. `clippy.toml` bans the calls;
//! this test makes sure nobody switches the ban off somewhere else.

use std::fs;
use std::path::Path;

/// Anything that, inside an `allow`, would silence `disallowed_methods`.
const SILENCERS: [&str; 4] = [
    "disallowed_methods",
    "clippy::all",
    "clippy::style",
    "allow(warnings",
];

/// Line numbers that silence the ban without `#[cfg(test)]` just above them.
fn violations(source: &str) -> Vec<usize> {
    let mut found = Vec::new();
    // True while inside a run of attributes that contains `#[cfg(test)]`.
    let mut test_only = false;
    for (index, line) in source.lines().enumerate() {
        let line = line.trim();
        if line == "#[cfg(test)]" {
            test_only = true;
        } else if SILENCERS.iter().any(|s| line.contains(s)) {
            if !test_only || line.starts_with("#!") {
                found.push(index + 1);
            }
        } else if !line.starts_with("#[") && !line.starts_with("//") {
            test_only = false;
        }
    }
    found
}

#[test]
fn an_allow_is_reported() {
    for silencer in SILENCERS {
        let source = format!("fn a() {{}}\n#[allow({silencer})]\nfn b() {{}}\n");
        assert_eq!(violations(&source), [2], "{silencer}");
    }
    assert_eq!(violations("#![allow(clippy::disallowed_methods)]"), [1]);
    assert_eq!(
        violations("#[cfg(test)]\nmod t {}\n#[allow(clippy::disallowed_methods)]\nfn b() {}"),
        [3]
    );
}

#[test]
fn an_allow_on_a_test_module_is_accepted() {
    let source = "#[cfg(test)]\n#[allow(clippy::disallowed_methods)]\nmod tests {}\n";
    assert!(violations(source).is_empty());
}

fn check(dir: &Path, exec: &Path, found: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path == exec {
            continue;
        }
        if path.is_dir() {
            check(&path, exec, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let source = fs::read_to_string(&path).unwrap();
            for line in violations(&source) {
                found.push(format!("{}:{line}", path.display()));
            }
        }
    }
}

#[test]
fn only_exec_and_test_modules_lift_the_ban() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    check(&src, &src.join("exec"), &mut found);
    assert!(found.is_empty(), "ban lifted outside exec: {found:#?}");
}
