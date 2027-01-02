use super::open_home;
use crate::providers::caches::tests::fixtures::set_age;
use crate::safety::System;

const LOGS: [(System, &str); 6] = [
    (
        System::Linux,
        ".cache/Google/AndroidStudio2026.1/log/idea.log",
    ),
    (
        System::Linux,
        ".cache/JetBrains/IntelliJIdea2026.3/log/idea.log",
    ),
    (
        System::MacOs,
        "Library/Logs/JetBrains/IntelliJIdea2026.3/idea.log",
    ),
    (
        System::Windows,
        "AppData/Local/JetBrains/IntelliJIdea2026.3/log/idea.log",
    ),
    (System::Linux, ".local/share/zed/logs/Zed.log"),
    (System::Windows, "AppData/Local/Zed/logs/Zed.log"),
];

#[test]
fn the_logs_of_the_last_days_are_not_ticked() {
    for (system, log) in LOGS {
        let home = open_home(system);
        let file = home.write(log);
        assert!(home.find_only().preselected, "{log}");
        set_age(&file, 2);
        assert!(!home.find_only().preselected, "{log}");
    }
}
