use super::{Folder, SYSTEMS, check_each, open_home};
use crate::model::{Risk, State};
use crate::providers::caches::tests::fixtures::{list_reasons, set_age};
use crate::rules::Start;
use crate::safety::System;

const ON_LINUX: [Folder; 5] = [
    Folder {
        caches: &[".cache/thumbnails"],
        stays: &[".local/share/gvfs-metadata/home", "Pictures/one.png"],
    },
    Folder {
        caches: &[
            ".cache/mesa_shader_cache",
            ".cache/mesa_shader_cache_db",
            ".cache/mesa_shader_cache_sf",
        ],
        stays: &[".cache/mesa_shader_cache_of_mine/one", ".drirc"],
    },
    Folder {
        caches: &[".cache/nvidia/GLCache", ".nv/GLCache"],
        stays: &[
            ".cache/nvidia/other/one",
            ".nv/ComputeCache/index",
            ".nvidia-settings-rc",
        ],
    },
    Folder {
        caches: &[".cache/yay/completion.cache", ".cache/yay/some-package"],
        stays: &[".cache/yay/vcs.json", ".config/yay/config.json"],
    },
    Folder {
        caches: &[".cache/paru/clone/some-package"],
        stays: &[
            ".cache/paru/devel.json",
            ".cache/paru/diff/some-package",
            ".cache/paru/packages.aur",
            ".config/paru/paru.conf",
            ".local/state/paru/devel.json",
        ],
    },
];
const ON_MACOS: [Folder; 1] = [Folder {
    caches: &[],
    stays: &[
        "Library/Logs/DiagnosticReports/one.ips",
        "Library/Logs/Tool/one.log",
        "Library/Logs/deepwash/journal.jsonl",
    ],
}];
const ON_WINDOWS: [Folder; 2] = [
    Folder {
        caches: &["AppData/Local/CrashDumps/tool.exe.1234.dmp"],
        stays: &[
            "AppData/Local/D3DSCache/1a2b/one",
            "AppData/Local/Microsoft/Windows/WER/ReportQueue/one/Report.wer",
        ],
    },
    Folder {
        caches: &["AppData/Local/Temp/one.tmp"],
        stays: &["AppData/Local/Temporary/one", "AppData/LocalLow/Temp/one"],
    },
];
const LISTS_OF_BUILT_PACKAGES: [&str; 2] = [".cache/yay/some-package", ".cache/paru/clone/one"];
const CRASH: &str = "AppData/Local/CrashDumps/tool.exe.1234.dmp";
const TEMPORARY: &str = "AppData/Local/Temp/one.tmp";

#[test]
fn what_stands_beside_the_caches_of_the_system_stays() {
    check_each(&[System::Linux], &ON_LINUX);
    check_each(&[System::MacOs], &ON_MACOS);
    check_each(&[System::Windows], &ON_WINDOWS);
}

#[test]
fn thumbnails_are_ticked_and_reports_of_crashes_are_not() {
    let home = open_home(System::Linux);
    home.write(".cache/thumbnails/normal/1a2b.png");
    assert!(home.find_only().preselected);
    let home = open_home(System::Windows);
    let report = home.write(CRASH);
    let old = home.find_only();
    assert_eq!((old.risk, &old.state), (Risk::Data, &State::Available));
    assert!(!old.preselected);
    set_age(&report, 6);
    let recent = home.find_only();
    assert!(!recent.preselected);
    assert!(list_reasons(&recent).contains(&"it changed in the last 7 days"));
}

#[test]
fn a_temporary_file_younger_than_7_days_is_not_ticked() {
    let home = open_home(System::Windows);
    let file = home.write(TEMPORARY);
    let old = home.find_only();
    assert_eq!((old.risk, &old.state), (Risk::Data, &State::Available));
    assert!(!old.preselected);
    assert_eq!(list_reasons(&old).len(), 1);
    set_age(&file, 6);
    let recent = home.find_only();
    assert!(!recent.preselected);
    assert!(list_reasons(&recent).contains(&"it changed in the last 7 days"));
}

#[test]
fn copies_of_recipes_are_not_ticked() {
    for package in LISTS_OF_BUILT_PACKAGES {
        let home = open_home(System::Linux);
        home.write(&format!("{package}/PKGBUILD"));
        let item = home.find_only();
        assert_eq!(item.risk, Risk::Costly, "{package}");
        assert!(!item.preselected, "{package}");
    }
}

#[test]
fn tmp_is_never_offered() {
    for system in SYSTEMS {
        let mut home = open_home(system);
        let rules = home.rules.iterate_for(system);
        let mut places = rules.flat_map(|rule| &rule.places);
        assert!(!places.any(|place| place.pattern.start() == Start::FilesystemRoot));
        for name in ["TMPDIR", "TEMP", "TMP"] {
            home.set_variable(name, home.path("Documents"));
        }
        home.write("Documents/letter.odt");
        home.write("tmp/one");
        assert!(home.list_found().is_empty(), "{system:?}");
    }
}
