use crate::support::{MadeUpHome, is_there};

#[test]
#[cfg_attr(target_os = "macos", ignore = "Touch ID exists there")]
fn a_system_without_touch_id_says_so_and_writes_nothing() {
    let home = MadeUpHome::new();
    for arguments in [
        &["touchid", "status"][..],
        &["touchid", "enable"],
        &["touchid", "enable", "--apply", "--yes"],
        &["touchid", "disable", "--apply"],
    ] {
        let ran = home.run(arguments);
        assert_eq!(ran.code, 4, "{ran:?}");
        assert!(ran.messages.contains("macOS only"), "{ran:?}");
        assert!(!ran.messages.contains("removed"), "{ran:?}");
    }
    let (code, document) = home.run_json(&["touchid", "status"]);
    assert_eq!((code, &document["command"]), (4, &"touchid".into()));
    assert_eq!(document["errors"].as_array().unwrap().len(), 1);
    assert!(!is_there(&home.locate_dirs().state));
}

#[test]
fn an_option_or_a_word_that_has_no_effect_is_refused() {
    let home = MadeUpHome::new();
    for arguments in [
        &["touchid"][..],
        &["touchid", "on"],
        &["touchid", "status", "--apply"],
        &["touchid", "enable", "--yes"],
        &["touchid", "enable", "--apply", "--no-journal"],
    ] {
        let ran = home.run(arguments);
        assert_eq!(ran.code, 2, "{arguments:?} {ran:?}");
    }
}
