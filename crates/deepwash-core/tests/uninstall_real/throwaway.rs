use std::env;
use std::path::Path;

const AGREEMENT: &str = "DEEPWASH_REAL_OWNER_TOOLS";
const APPLICATION: &str = "DEEPWASH_REAL_REMOVAL";
#[cfg(target_os = "linux")]
const GOES_TOO: &str = "DEEPWASH_REAL_REMOVAL_GOES_TOO";
const STAYS: &str = "DEEPWASH_REAL_REMOVAL_STAYS";
#[cfg(target_os = "linux")]
const IS_REFUSED: &str = "DEEPWASH_REAL_REMOVAL_IS_REFUSED";
#[cfg(target_os = "macos")]
const MARK: &str = "/Users/Shared/this-machine-may-lose-everything";
#[cfg(not(target_os = "macos"))]
const MARK: &str = "/this-machine-may-lose-everything";
pub const LAST_LINE: &str = "THE REAL REMOVAL WAS CHECKED TO THE END";

pub struct Role {
    pub application: String,
    #[cfg(target_os = "linux")]
    pub goes_too: Vec<String>,
    pub stays: Vec<String>,
    #[cfg(target_os = "linux")]
    pub is_refused: bool,
}

pub fn find_role() -> Option<Role> {
    let agreement = env::var(AGREEMENT).ok();
    let application = env::var(APPLICATION).ok();
    let has_the_mark = Path::new(MARK).is_file();
    Some(Role {
        application: choose_application(agreement.as_deref(), has_the_mark, application)?,
        #[cfg(target_os = "linux")]
        goes_too: read_names(GOES_TOO),
        stays: read_names(STAYS),
        #[cfg(target_os = "linux")]
        is_refused: env::var_os(IS_REFUSED).is_some(),
    })
}

fn read_names(variable: &str) -> Vec<String> {
    let names = env::var(variable).unwrap_or_default();
    names.split_whitespace().map(str::to_string).collect()
}

fn choose_application(
    agreement: Option<&str>,
    has_the_mark: bool,
    application: Option<String>,
) -> Option<String> {
    let agreement = agreement?;
    assert_eq!(agreement, "1", "{AGREEMENT} accepts 1 only");
    assert!(
        has_the_mark,
        "this machine has no file '{MARK}', so somebody may use it. Nothing was started"
    );
    Some(application.unwrap_or_else(|| panic!("{APPLICATION} names no application")))
}

#[test]
fn nothing_starts_without_the_variable() {
    let application = || Some("application:apt:draw".into());
    assert_eq!(choose_application(None, true, application()), None);
    let chosen = choose_application(Some("1"), true, application());
    assert_eq!(chosen, application());
}

#[test]
#[should_panic(expected = "somebody may use it")]
fn a_machine_without_the_mark_is_refused() {
    choose_application(Some("1"), false, Some("application:apt:draw".into()));
}

#[test]
#[should_panic(expected = "accepts 1 only")]
fn another_value_is_refused() {
    choose_application(Some("yes"), true, Some("application:apt:draw".into()));
}
