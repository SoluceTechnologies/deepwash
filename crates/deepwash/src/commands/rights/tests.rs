use super::{refuse_sudo, warn_about_administrator};
use crate::exit::Exit;

#[test]
fn sudo_is_refused_with_the_words_of_the_command() {
    for (command, what_it_cleans) in [("purge", "projects"), ("clean", "caches")] {
        let failure = refuse_sudo(command, what_it_cleans, true).unwrap_err();
        assert_eq!(failure.exit, Exit::Refused);
        for expected in [command, what_it_cleans, "without sudo"] {
            assert!(failure.message.contains(expected), "{}", failure.message);
        }
        assert_eq!(refuse_sudo(command, what_it_cleans, false), Ok(()));
    }
}

#[test]
fn a_real_administrator_account_is_allowed_with_a_warning() {
    assert!(warn_about_administrator(true).is_some());
    assert!(warn_about_administrator(false).is_none());
}
