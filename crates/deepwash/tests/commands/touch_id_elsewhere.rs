use crate::support::{MadeUpHome, is_there};

#[test]
#[cfg_attr(target_os = "macos", ignore = "Touch ID exists there")]
fn a_system_without_touch_id_says_so_and_writes_nothing() {
    let home = MadeUpHome::new();
    let ran = home.run(&["touchid"]);
    assert_eq!(ran.code, 4, "{ran:?}");
    assert!(ran.messages.contains("macOS only"), "{ran:?}");
    let (code, document) = home.run_json(&["touchid"]);
    assert_eq!((code, &document["command"]), (4, &"touchid".into()));
    assert_eq!(document["errors"].as_array().unwrap().len(), 1);
    assert!(!is_there(&home.locate_dirs().state));
}

#[test]
fn nothing_switches_it() {
    let home = MadeUpHome::new();
    for (arguments, told) in [
        (
            &["touchid", "enable"][..],
            "'deepwash touchid' changes nothing",
        ),
        (
            &["touchid", "disable", "--apply"],
            "'deepwash touchid' changes nothing",
        ),
        (&["touchid", "status"], "'deepwash touchid' changes nothing"),
        (&["touchid", "--apply"], "--apply has no effect"),
        (&["touchid", "--yes"], "--yes has no effect"),
    ] {
        let ran = home.run(arguments);
        assert_eq!(ran.code, 2, "{arguments:?} {ran:?}");
        assert!(ran.messages.contains(told), "{arguments:?} {ran:?}");
    }
}
