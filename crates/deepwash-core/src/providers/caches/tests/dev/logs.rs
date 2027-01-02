use super::open_home;
use crate::providers::caches::tests::fixtures::set_age;
use crate::safety::System;

const LOGS: [(System, &str); 17] = [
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
    (System::Linux, ".config/obs-studio/logs/one.txt"),
    (
        System::MacOs,
        "Library/Application Support/obs-studio/crashes/one.txt",
    ),
    (System::Windows, "AppData/Roaming/obs-studio/logs/one.txt"),
    (System::Linux, ".local/share/zed/logs/Zed.log"),
    (System::Windows, "AppData/Local/Zed/logs/Zed.log"),
    (System::Linux, ".azure/logs/az.log"),
    (System::Windows, ".azure/logs/az.log"),
    (System::MacOs, ".config/gcloud/logs/2027.01.01/one.log"),
    (System::Windows, ".vagrant.d/tmp/box1a2b"),
    (System::Linux, ".claude/debug/one.txt"),
    (System::MacOs, ".codex/log/codex-tui.log"),
    (System::Windows, ".copilot/logs/process-1-2.log"),
    (System::Linux, ".local/share/opencode/log/opencode.log"),
];

#[test]
fn the_logs_of_the_last_days_are_not_ticked() {
    for (system, log) in LOGS {
        let home = open_home(system);
        let file = home.write(log);
        assert!(home.find_only().preselected, "{log}");
        set_age(&file, 1);
        assert!(!home.find_only().preselected, "{log}");
    }
}
