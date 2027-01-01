use std::fs;
use std::path::Path;

use super::fixtures::Workshop;
use super::namespace::{may_mount, mount, unmount};
use crate::safety::Refusal;
use crate::safety::tests::browser_caches::CHROME;
use crate::safety::tests::fixtures::{GateOptions, describe_folder};

const PRECIOUS: [(&str, &[&str]); 5] = [
    ("Default", &["Network/Cookies", "Login Data/passwords"]),
    ("Profile 1", &["Network/Cookies", "Login Data/passwords"]),
    (".mozilla/firefox", &["a1b2c3d4.default/key4.db"]),
    ("Documents", &["letters/old/letter"]),
    (
        "homes",
        &[
            "other/.config/google-chrome/Default/Cookies",
            "other/.config/google-chrome/Default/Cache/entry",
            "other/Documents/letters/letter",
        ],
    ),
];

fn locate_source(name: &str) -> String {
    match name {
        "Default" | "Profile 1" => format!("{CHROME}/{name}"),
        elsewhere => elsewhere.to_string(),
    }
}

fn refuse_everything_mounted(source: &str, files: &[&str], place: &str) {
    let mut workshop = Workshop::new();
    workshop.reads_real_mounts = true;
    let source = workshop.home.create_folder(&locate_source(source));
    for file in files {
        let file = source.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "only copy").unwrap();
    }
    let place = workshop.home.create_folder(&format!("{CHROME}/{place}"));
    let homes = workshop.home.create_folder("homes");
    mount(&homes, Path::new("/home"));
    mount(&source, &place);
    for file in files {
        for folder in place.join(file).ancestors() {
            if folder == place {
                break;
            }
            for root in [&place, folder.parent().unwrap()] {
                workshop.plan.items.clear();
                workshop.add_item(describe_folder(folder, root));
                let gate = workshop.home.build_gate(GateOptions {
                    reads_real_mounts: true,
                    ..GateOptions::default()
                });
                let outcome = gate.check(&workshop.plan.items[0]);
                let applied = workshop.apply_everything();
                let text = fs::read_to_string(source.join(file)).unwrap_or_default();
                assert_eq!(text, "only copy", "{}", folder.display());
                assert!(outcome.is_err(), "{}", folder.display());
                assert_eq!(applied.report.removed, 0, "{}", folder.display());
            }
        }
    }
    unmount(&place);
    unmount(Path::new("/home"));
}

#[test]
fn nothing_mounted_at_or_inside_an_open_cache_is_removed() {
    if !may_mount(
        module_path!(),
        "nothing_mounted_at_or_inside_an_open_cache_is_removed",
    ) {
        return;
    }
    for (source, files) in PRECIOUS {
        for place in ["Default/Cache/x", "Default/Cache"] {
            if source == "Default" && place == "Default/Cache" {
                continue;
            }
            refuse_everything_mounted(source, files, place);
        }
    }
}

#[test]
fn the_rules_of_other_homes_hold_inside_an_open_cache() {
    if !may_mount(
        module_path!(),
        "the_rules_of_other_homes_hold_inside_an_open_cache",
    ) {
        return;
    }
    let workshop = Workshop::new();
    let home = &workshop.home;
    let homes = home.create_folder("homes");
    let place = home.create_folder(&format!("{CHROME}/Default/Cache/x"));
    mount(&homes, Path::new("/home"));
    mount(&homes, &place);
    let gate = home.open_gate();
    for below in [
        "other",
        "other/.mozilla/firefox",
        "other/.config/google-chrome/Default",
        "other/.config/google-chrome/Default/Cache",
    ] {
        home.create_folder(&format!("homes/{below}"));
        let outcome = gate.check(&home.describe(&place.join(below)));
        let is_refused = matches!(outcome, Err(Refusal::Protected { .. }));
        assert!(is_refused, "{below}: {outcome:?}");
    }
    unmount(&place);
    unmount(Path::new("/home"));
}

#[test]
fn a_mounted_user_data_folder_inside_an_open_cache_is_refused_by_the_row_around_it() {
    let workshop = Workshop::new();
    let home = &workshop.home;
    let inner = home.create_folder(&format!("{CHROME}/Default/Cache/inner"));
    let cache = home.create_folder(&format!("{CHROME}/Default/Cache/inner/Default/Cache"));
    let gate = home.build_gate(GateOptions {
        mounted: vec![inner.clone()],
        variables: vec![("CHROME_USER_DATA_DIR", inner.clone())],
        ..GateOptions::default()
    });
    let outcome = gate.check(&describe_folder(&cache, &inner));
    let is_refused = matches!(outcome, Err(Refusal::MountInside { .. }));
    assert!(is_refused, "{outcome:?}");
}

#[test]
fn a_folder_that_is_a_profile_by_its_identity_is_refused() {
    if !may_mount(
        module_path!(),
        "a_folder_that_is_a_profile_by_its_identity_is_refused",
    ) {
        return;
    }
    let workshop = Workshop::new();
    let home = &workshop.home;
    let real_cache = home.create_folder(&format!("{CHROME}/Default/Cache"));
    home.create_folder(&format!("{CHROME}/Default/Local Storage"));
    let gate = home.open_gate();
    for place in [
        home.create_folder("projects/app/target"),
        home.create_folder(&format!("{CHROME}/Profile 1/Cache")),
    ] {
        mount(&home.path(CHROME), &place);
        for below in ["", "Default", "Default/Cache", "Default/Local Storage"] {
            let outcome = gate.check(&home.describe(&place.join(below)));
            let is_refused = matches!(outcome, Err(Refusal::Protected { .. }));
            assert!(is_refused, "{} {below}: {outcome:?}", place.display());
        }
        assert!(gate.check(&home.describe(&real_cache)).is_ok());
        unmount(&place);
    }
}

#[test]
fn a_cache_goes_when_the_settings_have_a_disk_of_their_own_and_the_root_is_the_user_data() {
    if !may_mount(
        module_path!(),
        "a_cache_goes_when_the_settings_have_a_disk_of_their_own_and_the_root_is_the_user_data",
    ) {
        return;
    }
    let mut workshop = Workshop::new();
    workshop.reads_real_mounts = true;
    let settings = workshop.home.create_folder(".config");
    mount(&workshop.home.create_folder("disk"), &settings);
    let entry = workshop
        .home
        .create_file(&format!("{CHROME}/Default/Cache/entry"));
    let cookies = workshop
        .home
        .create_file(&format!("{CHROME}/Default/Cookies"));
    let cache = entry.parent().unwrap();

    workshop.add_folder("home as root", cache);
    let applied = workshop.apply_everything();
    let reason = applied.explain_skip("home as root");
    assert!(reason.contains("filesystem is mounted"), "{reason}");
    assert!(entry.exists());

    workshop.plan.items.clear();
    workshop.add_item(describe_folder(cache, &workshop.home.path(CHROME)));
    let applied = workshop.apply_everything();
    assert_eq!(applied.report.removed, 1);
    assert!(!cache.exists() && cookies.exists());
    unmount(&settings);
}
