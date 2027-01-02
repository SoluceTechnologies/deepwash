use serde_json::Value;

use crate::support::{MadeUpHome, Ran, is_there};

const FINGERPRINT: &str = "1-2-3-4";

pub fn read_reason(ran: &Ran) -> String {
    let mut lines = ran.results.lines();
    let answer: Value = serde_json::from_str(lines.next().unwrap()).unwrap();
    assert_eq!(lines.next(), None, "{ran:?}");
    assert_eq!(answer["outcome"], "left_whole", "{ran:?}");
    answer["reason"].as_str().unwrap().to_string()
}

#[test]
fn it_refuses_to_run_without_the_rights_of_the_administrator_and_leaves_no_trace() {
    let home = MadeUpHome::new();
    home.write_config("keep = 7");
    let cache = home.create_cache();
    for rule in ["system-caches", "apt-clean", cache.to_str().unwrap()] {
        let ran = home.run(&["elevated", rule, "--expect", FINGERPRINT]);
        assert_eq!(ran.code, 3, "{ran:?}");
        let reason = read_reason(&ran);
        assert!(
            reason.contains("only with the rights of the administrator"),
            "{reason}"
        );
    }
    assert!(is_there(&cache) && !is_there(&home.locate_dirs().state));
}

#[test]
fn it_takes_a_rule_and_a_fingerprint_and_nothing_else() {
    let home = MadeUpHome::new();
    for arguments in [
        &["elevated"][..],
        &["elevated", "system-caches"],
        &["elevated", "--expect", FINGERPRINT],
        &["elevated", "system-caches", "/", "--expect", FINGERPRINT],
        &[
            "elevated",
            "system-caches",
            "--expect",
            FINGERPRINT,
            "--apply",
        ],
    ] {
        let ran = home.run(arguments);
        assert_eq!(ran.code, 2, "{ran:?}");
        assert_eq!(ran.results, "", "{ran:?}");
    }
}

#[test]
fn the_help_does_not_offer_it_to_a_person() {
    let ran = MadeUpHome::new().run(&["--help"]);
    assert!(!ran.results.contains("elevated"), "{}", ran.results);
}
