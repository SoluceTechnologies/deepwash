use std::fs;
use std::path::Path;

const SILENCERS: [&str; 5] = [
    "disallowed_methods",
    "clippy::disallowed_methods",
    "clippy::all",
    "clippy::style",
    "warnings",
];

struct Attribute {
    start: usize,
    end: usize,
    code: String,
}

fn read_attribute(source: &str, start: usize) -> Option<Attribute> {
    let text = &source[start..];
    if !text.starts_with("#[") && !text.starts_with("#![") {
        return None;
    }
    let mut code = String::new();
    let mut depth = 0;
    let mut is_in_string = false;
    let mut is_escaped = false;
    for (offset, character) in text.char_indices() {
        if is_in_string {
            is_in_string = is_escaped || character != '"';
            is_escaped = !is_escaped && character == '\\';
            continue;
        }
        is_in_string = character == '"';
        code.push(character);
        if character == '[' {
            depth += 1;
        } else if character == ']' {
            depth -= 1;
            if depth == 0 {
                let end = start + offset + 1;
                return Some(Attribute { start, end, code });
            }
        }
    }
    None
}

fn lifts_the_ban(attribute: &Attribute) -> bool {
    let words: Vec<&str> = attribute
        .code
        .split(|character: char| !(character.is_alphanumeric() || "_:".contains(character)))
        .collect();
    words.iter().any(|word| ["allow", "expect"].contains(word))
        && words.iter().any(|word| SILENCERS.contains(word))
}

fn find_lifted_ban_lines(source: &str) -> Vec<usize> {
    let mut line_numbers = Vec::new();
    let mut end_of_test_only_attributes: Option<usize> = None;
    let mut end_of_previous_attribute = 0;
    for (start, _) in source.match_indices('#') {
        if start < end_of_previous_attribute {
            continue;
        }
        let Some(attribute) = read_attribute(source, start) else {
            continue;
        };
        end_of_previous_attribute = attribute.end;
        let follows_test_marker = end_of_test_only_attributes
            .is_some_and(|end| source[end..attribute.start].trim().is_empty());
        let is_test_only = attribute.code == "#[cfg(test)]"
            || follows_test_marker && !attribute.code.starts_with("#!");
        end_of_test_only_attributes = is_test_only.then_some(attribute.end);
        if !is_test_only && lifts_the_ban(&attribute) {
            line_numbers.push(source[..start].matches('\n').count() + 1);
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
