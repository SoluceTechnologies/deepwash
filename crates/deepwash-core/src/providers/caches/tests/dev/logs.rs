use super::open_home;
use crate::providers::caches::tests::fixtures::set_age;
use crate::safety::System;

#[test]
fn the_logs_of_the_last_days_are_not_ticked() {
    let log = ".cache/Google/AndroidStudio2026.1/log";
    let home = open_home(System::Linux);
    let file = home.write(&format!("{log}/idea.log"));
    assert!(home.find_only().preselected);
    set_age(&file, 2);
    assert!(!home.find_only().preselected);
}
