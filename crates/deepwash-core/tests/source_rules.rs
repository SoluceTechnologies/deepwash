use std::collections::BTreeSet;
use std::fs;
use std::ops::Range;
use std::path::Path;

const BANNED_LINT: &str = "disallowed_methods";
const LINT_GROUPS: [&str; 3] = ["clippy::all", "clippy::style", "warnings"];
const TEST_MARKER: &str = "#[cfg(test)]";
const PATH_REDIRECTIONS: [&str; 4] = ["#[path", "#![path", ",path=\"", ",path=r"];

fn find_test_only_attributes(source: &str) -> Vec<Range<usize>> {
    source
        .match_indices(TEST_MARKER)
        .filter_map(|(marker_start, _)| {
            let following = source[marker_start + TEST_MARKER.len()..].trim_start();
            if !following.starts_with("#[allow(") {
                return None;
            }
            let start = source.len() - following.len();
            let length = following.find(")]")?;
            Some(start..start + length)
        })
        .collect()
}

fn find_banned_lint_mentions(source: &str) -> impl Iterator<Item = usize> {
    source.match_indices(BANNED_LINT).map(|(start, _)| start)
}

fn lifts_a_lint_group(text_after_keyword: &str) -> bool {
    let Some(arguments) = text_after_keyword.trim_start().strip_prefix('(') else {
        return false;
    };
    let lint_names: String = arguments
        .split(['"', ')'])
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .collect();
    lint_names
        .split(',')
        .any(|name| name.contains('$') || LINT_GROUPS.contains(&name))
}

fn find_lifted_groups(source: &str) -> impl Iterator<Item = usize> {
    ["allow", "expect"].into_iter().flat_map(move |keyword| {
        source
            .match_indices(keyword)
            .filter(move |(start, _)| {
                let is_part_of_another_name = source[..*start].ends_with(|previous: char| {
                    previous.is_alphanumeric() || previous == '_' || previous == '.'
                });
                !is_part_of_another_name && lifts_a_lint_group(&source[start + keyword.len()..])
            })
            .map(|(start, _)| start)
    })
}

fn count_line(source: &str, position: usize) -> usize {
    source[..position].matches('\n').count() + 1
}

fn find_module_redirections(source: &str) -> Vec<usize> {
    let mut compact = String::with_capacity(source.len());
    let mut original_positions = Vec::with_capacity(source.len());
    for (position, character) in source.char_indices() {
        if !character.is_whitespace() {
            compact.push(character);
            original_positions.resize(compact.len(), position);
        }
    }
    PATH_REDIRECTIONS
        .iter()
        .flat_map(|redirection| compact.match_indices(redirection))
        .map(|(start, found)| original_positions[start + found.len() - 1])
        .collect()
}

fn find_lifted_ban_lines(source: &str) -> Vec<usize> {
    let test_only_attributes = find_test_only_attributes(source);
    let lifts = find_banned_lint_mentions(source)
        .chain(find_lifted_groups(source))
        .filter(|start| {
            !test_only_attributes
                .iter()
                .any(|attribute| attribute.contains(start))
        })
        .chain(find_module_redirections(source));
    let line_numbers: BTreeSet<usize> =
        lifts.map(|position| count_line(source, position)).collect();
    line_numbers.into_iter().collect()
}

#[test]
fn an_allow_is_reported() {
    for silencer in [BANNED_LINT].into_iter().chain(LINT_GROUPS) {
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

#[test]
fn a_lint_group_is_reported_in_any_position_and_on_several_lines() {
    for attribute in [
        "#[allow(dead_code, warnings)]",
        "#[expect(warnings)]",
        "#[allow(\n    warnings,\n    reason = \"]\"\n)]",
        "#[expect(\n    dead_code,\n    clippy::all\n)]",
        "#[cfg_attr(unix, allow(warnings))]",
    ] {
        let source = format!("fn a() {{}}\n{attribute}\nfn b() {{}}\n");
        assert_eq!(find_lifted_ban_lines(&source), [2], "{attribute}");
    }
}

#[test]
fn a_reason_or_a_call_that_only_mentions_a_lint_is_accepted() {
    let source = "#[allow(dead_code, reason = \"no warnings, \\\"clippy::all\\\"\")]\n\
                  fn a() {\n    value.expect(\"warnings\");\n}\n";
    assert!(find_lifted_ban_lines(source).is_empty());
}

#[test]
fn a_banned_call_cannot_be_allowed_by_dressing_it_up() {
    for bypass in [
        "#[allow(clippy::disallowed_methods, reason = r#\"a \" b\"#)]",
        "lift!(clippy::disallowed_methods);",
        "macro_rules! lift { ($lint:path) => { #[allow($lint)] fn b() {} } }",
        "lift!(allow(warnings));",
        "#[path = \"../elsewhere.rs\"]",
        "#[cfg_attr(unix, path = \"unix.rs\")]",
        "#[cfg(test)]\n#[path = \"../elsewhere.rs\"]",
        "#[cfg_attr(\n    unix,\n    path = \"unix.rs\")]",
        "#[cfg_attr(unix,\n    path\n    = r\"unix.rs\")]",
        "#[\n    path = \"../elsewhere.rs\"]",
    ] {
        let source = format!("fn a() {{}}\n{bypass}\nmod b;\n");
        let last_line = 1 + bypass.lines().count();
        assert_eq!(find_lifted_ban_lines(&source), [last_line], "{bypass}");
    }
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
    let core_folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let exec_folder = core_folder.join("src").join("exec");
    let mut violations = Vec::new();
    for source_folder in [
        core_folder.join("src"),
        core_folder.join("..").join("deepwash").join("src"),
    ] {
        collect_violations(&source_folder, &exec_folder, &mut violations);
    }
    assert!(
        violations.is_empty(),
        "ban lifted outside exec: {violations:#?}"
    );
}
