use std::env;
use std::path::{Path, PathBuf};

const AGREEMENT: &str = "DEEPWASH_REAL_OWNER_TOOLS";
const RULE: &str = "DEEPWASH_REAL_OWNER_RULE";
const ONLY_PREVIEW: &str = "DEEPWASH_REAL_OWNER_PREVIEW_ONLY";
const MUST_GO: &str = "DEEPWASH_REAL_OWNER_MUST_GO";
const MUST_STAY: &str = "DEEPWASH_REAL_OWNER_MUST_STAY";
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
    Ok(rule.map(|rule| Role {
        rule,
        only_previews: env::var_os(ONLY_PREVIEW).is_some(),
        must_go: read_places(MUST_GO),
        must_stay: read_places(MUST_STAY),
    }))
}

fn read_places(variable: &str) -> Vec<PathBuf> {
    let places = env::var(variable).unwrap_or_default();
    let places = places.split(':').filter(|place| !place.is_empty());
    places.map(PathBuf::from).collect()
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
