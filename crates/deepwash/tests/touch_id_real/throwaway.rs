use std::env;
use std::path::Path;

const PASSWORD: &str = "DEEPWASH_REAL_TOUCH_ID_PASSWORD";
const MARK: &str = "/private/var/db/this-machine-may-lose-everything";

pub fn find_password() -> Option<String> {
    choose_password(env::var(PASSWORD).ok(), Path::new(MARK).is_file())
}

fn choose_password(password: Option<String>, has_the_mark: bool) -> Option<String> {
    let password = password?;
    assert!(
        has_the_mark,
        "this machine has no file '{MARK}', so somebody may use it. Nothing was started"
    );
    Some(password)
}

#[test]
fn nothing_starts_without_the_password_of_the_throwaway_account() {
    assert_eq!(choose_password(None, true), None);
}

#[test]
#[should_panic(expected = "somebody may use it")]
fn a_machine_without_the_mark_is_refused() {
    choose_password(Some("any".into()), false);
}
