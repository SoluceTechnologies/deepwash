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

pub fn find_role() -> Option<Role> {
    let agreement = env::var(AGREEMENT).ok();
    let rule = env::var(RULE).ok();
    let rule = choose_rule(agreement.as_deref(), Path::new(MARK).is_file(), rule)?;
    Some(Role {
        rule,
        only_previews: env::var_os(ONLY_PREVIEW).is_some(),
        must_go: read_places(MUST_GO),
        must_stay: read_places(MUST_STAY),
    })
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
) -> Option<String> {
    let agreement = agreement?;
    assert_eq!(agreement, "1", "{AGREEMENT} accepts 1 only");
    assert!(
        has_the_mark,
        "this machine has no file '{MARK}', so somebody may use it. Nothing was started"
    );
    Some(rule.unwrap_or_else(|| panic!("{RULE} names no rule")))
}

#[test]
fn nothing_starts_without_the_variable() {
    assert_eq!(choose_rule(None, true, Some("apt-clean".into())), None);
    assert_eq!(choose_rule(None, false, None), None);
}

#[test]
fn both_signs_together_give_the_rule() {
    let rule = choose_rule(Some("1"), true, Some("apt-clean".into()));
    assert_eq!(rule.as_deref(), Some("apt-clean"));
}

#[test]
#[should_panic(expected = "somebody may use it")]
fn a_machine_without_the_mark_is_refused() {
    choose_rule(Some("1"), false, Some("apt-clean".into()));
}

#[test]
#[should_panic(expected = "accepts 1 only")]
fn another_value_is_refused() {
    choose_rule(Some("0"), true, Some("apt-clean".into()));
}
