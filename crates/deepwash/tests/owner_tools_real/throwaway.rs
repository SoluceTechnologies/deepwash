use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const AGREEMENT: &str = "DEEPWASH_REAL_OWNER_TOOLS";
const RULE: &str = "DEEPWASH_REAL_OWNER_RULE";
const ONLY_PREVIEW: &str = "DEEPWASH_REAL_OWNER_PREVIEW_ONLY";
const LIST_OF_WHAT_MUST_GO: &str = "DEEPWASH_REAL_OWNER_LIST_OF_WHAT_MUST_GO";
const LIST_OF_WHAT_MUST_STAY: &str = "DEEPWASH_REAL_OWNER_LIST_OF_WHAT_MUST_STAY";
const MARK: &str = if cfg!(windows) {
    r"C:\this-machine-may-lose-everything"
} else {
    "/this-machine-may-lose-everything"
};

pub struct Role {
    pub rule: String,
    pub only_previews: bool,
    pub must_go: Vec<PathBuf>,
    pub must_stay: Vec<PathBuf>,
}

pub fn find_role() -> Result<Option<Role>, String> {
    let agreement = env::var(AGREEMENT).ok();
    let rule = env::var(RULE).ok();
    let rule = choose_rule(agreement.as_deref(), Path::new(MARK).is_file(), rule)?;
    let Some(rule) = rule else {
        return Ok(None);
    };
    Ok(Some(Role {
        rule,
        only_previews: env::var_os(ONLY_PREVIEW).is_some(),
        must_go: read_list_named_by(LIST_OF_WHAT_MUST_GO)?,
        must_stay: read_list_named_by(LIST_OF_WHAT_MUST_STAY)?,
    }))
}

fn read_list_named_by(variable: &str) -> Result<Vec<PathBuf>, String> {
    env::var_os(variable).map_or(Ok(Vec::new()), |list| read_list(Path::new(&list)))
}

fn read_list(list: &Path) -> Result<Vec<PathBuf>, String> {
    let text = fs::read_to_string(list).map_err(|error| format!("{list:?}: {error}"))?;
    let places: Vec<PathBuf> = text.lines().map(PathBuf::from).collect();
    if places.is_empty() || !places.iter().all(|place| place.is_absolute()) {
        return Err(format!(
            "{list:?} must hold one full path on each line: {text:?}"
        ));
    }
    Ok(places)
}

fn choose_rule(
    agreement: Option<&str>,
    has_the_mark: bool,
    rule: Option<String>,
) -> Result<Option<String>, String> {
    match agreement {
        None => Ok(None),
        Some("1") if !has_the_mark => Err(format!(
            "this machine has no file '{MARK}', so somebody may use it. Nothing was started"
        )),
        Some("1") => match rule {
            Some(rule) => Ok(Some(rule)),
            None => Err(format!("{RULE} names no rule")),
        },
        Some(other) => Err(format!("{AGREEMENT} accepts 1 only, not '{other}'")),
    }
}

#[test]
fn nothing_starts_without_the_variable() {
    for has_the_mark in [true, false] {
        let chosen = choose_rule(None, has_the_mark, Some("apt-clean".into()));
        assert_eq!(chosen, Ok(None));
    }
}

#[test]
fn both_signs_together_give_the_rule() {
    let chosen = choose_rule(Some("1"), true, Some("apt-clean".into()));
    assert_eq!(chosen, Ok(Some("apt-clean".into())));
}

#[test]
fn everything_else_is_refused() {
    let rule = || Some("apt-clean".to_string());
    for (agreement, has_the_mark, rule, expected) in [
        ("1", false, rule(), "somebody may use it"),
        ("0", true, rule(), "accepts 1 only"),
        ("", true, rule(), "accepts 1 only"),
        ("1", true, None, "names no rule"),
    ] {
        let reason = choose_rule(Some(agreement), has_the_mark, rule).unwrap_err();
        assert!(reason.contains(expected), "{reason}");
    }
}

#[cfg(unix)]
#[test]
fn what_was_planted_is_read_in_a_file_with_one_path_on_each_line() {
    let folder = tempfile::TempDir::new().unwrap();
    let list = folder.path().join("list");
    fs::write(&list, "/nix/store/a\n/var/log/b:c d\n").unwrap();
    let expected = ["/nix/store/a", "/var/log/b:c d"].map(PathBuf::from);
    assert_eq!(read_list(&list).unwrap(), expected);
    for text in ["", "\n", "relative\n", "/a\n\n/b\n"] {
        fs::write(&list, text).unwrap();
        assert!(read_list(&list).is_err(), "{text:?}");
    }
    assert!(read_list(&folder.path().join("missing")).is_err());
}

#[test]
fn the_workflow_puts_no_planted_path_into_the_environment() {
    let workflow = include_str!("../../../../.github/workflows/owner-tools.yml");
    let kept = workflow.lines().filter(|line| line.contains("GITHUB_ENV"));
    let named: Vec<&str> = kept.filter(|line| line.contains("MUST_")).collect();
    assert!(named.len() >= 2, "{named:?}");
    for line in named {
        let (_, value) = line.split_once('=').unwrap();
        assert!(value.starts_with("$RUNNER_TEMP/must-"), "{line}");
    }
}

#[test]
fn the_workflow_starts_dism_only_on_a_machine_with_the_mark() {
    let workflow = include_str!("../../../../.github/workflows/owner-tools.yml");
    let (before, after) = workflow.split_once("Start-Process").unwrap();
    assert!(!after.contains("Start-Process"));
    let (_, step) = before.rsplit_once("- name: ").unwrap();
    let refusal = step.find("-not (Test-Path -PathType Leaf $mark)").unwrap();
    assert!(step[refusal..].contains("throw "), "{step}");
    for condition in [
        "if: matrix.rule == 'component-store'",
        "$mark = 'C:\\this-machine-may-lose-everything'",
        "$env:DEEPWASH_REAL_OWNER_TOOLS -ne '1'",
    ] {
        assert!(step.contains(condition), "{condition}: {step}");
    }
}
