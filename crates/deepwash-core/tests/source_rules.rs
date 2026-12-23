use std::fs;
use std::path::Path;

const SILENCERS: [&str; 4] = [
    "disallowed_methods",
    "clippy::all",
    "clippy::style",
    "allow(warnings",
];

fn find_lifted_ban_lines(source: &str) -> Vec<usize> {
    let mut line_numbers = Vec::new();
    let mut is_in_test_only_attributes = false;
    for (index, line) in source.lines().enumerate() {
        let line = line.trim();
        if line == "#[cfg(test)]" {
            is_in_test_only_attributes = true;
        } else if SILENCERS.iter().any(|silencer| line.contains(silencer)) {
            if !is_in_test_only_attributes || line.starts_with("#!") {
                line_numbers.push(index + 1);
            }
        } else if !line.starts_with("#[") && !line.starts_with("//") {
            is_in_test_only_attributes = false;
        }
    }
    line_numbers
}

#[test]
fn an_allow_is_reported() {
    for silencer in SILENCERS {
        let source = format!("fn a() {{}}\n#[allow({silencer})]\nfn b() {{}}\n");
        assert_eq!(find_lifted_ban_lines(&source), [2], "{silencer}");
    }
    assert_eq!(
        find_lifted_ban_lines("#![allow(clippy::disallowed_methods)]"),
        [1]
    );
    assert_eq!(
        find_lifted_ban_lines(
            "#[cfg(test)]\nmod t {}\n#[allow(clippy::disallowed_methods)]\nfn b() {}"
        ),
        [3]
    );
}

#[test]
fn an_allow_on_a_test_module_is_accepted() {
    let source = "#[cfg(test)]\n#[allow(clippy::disallowed_methods)]\nmod tests {}\n";
    assert!(find_lifted_ban_lines(source).is_empty());
}

fn collect_violations(folder: &Path, exec_folder: &Path, violations: &mut Vec<String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path == exec_folder {
            continue;
        }
        if path.is_dir() {
            collect_violations(&path, exec_folder, violations);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let source = fs::read_to_string(&path).unwrap();
            for line_number in find_lifted_ban_lines(&source) {
                violations.push(format!("{}:{line_number}", path.display()));
            }
        }
    }
}

#[test]
fn only_exec_and_test_modules_lift_the_ban() {
    let source_folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut violations = Vec::new();
    collect_violations(&source_folder, &source_folder.join("exec"), &mut violations);
    assert!(
        violations.is_empty(),
        "ban lifted outside exec: {violations:#?}"
    );
}
