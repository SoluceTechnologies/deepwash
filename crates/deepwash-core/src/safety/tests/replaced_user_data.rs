use std::fs;
use std::path::Path;

use super::browser_caches::CHROME;
use super::fixtures::{GateOptions, TemporaryHome, describe_folder};
use crate::safety::Refusal;

#[test]
fn a_mount_between_the_item_and_the_user_data_folder_is_refused_whatever_the_root() {
    let home = TemporaryHome::new();
    let inside = home.create_folder(&format!("{CHROME}/Default/Cache/x/y/Network"));
    let user_data = home.path(CHROME);
    let check = |mounted: &str, root: &Path| {
        let gate = home.build_gate(GateOptions {
            mounted: vec![user_data.join(mounted)],
            ..GateOptions::default()
        });
        gate.check(&describe_folder(&inside, root))
    };
    let roots = inside.ancestors().skip(1);
    for root in roots.take_while(|root| root.starts_with(&user_data)) {
        for mounted in [
            "Default/Cache/x/y",
            "Default/Cache/x",
            "Default/Cache",
            "Default",
        ] {
            let outcome = check(mounted, root);
            let is_refused = matches!(outcome, Err(Refusal::MountInside { .. }));
            assert!(is_refused, "{mounted} {}: {outcome:?}", root.display());
        }
        assert!(check("", root).is_ok(), "{}", root.display());
    }
    assert!(check("", &home.dirs.home).is_err());
}

#[test]
fn a_user_data_folder_made_after_the_gate_opened_stays_closed() {
    let home = TemporaryHome::new();
    let gate = home.open_gate();
    let cache = home.create_folder(&format!("{CHROME}/Default/Cache"));
    let outcome = gate.check(&home.describe(&cache));
    assert!(matches!(outcome, Err(Refusal::Protected { .. })));
}

#[test]
fn a_user_data_folder_renamed_into_a_cache_after_the_gate_opened_is_refused() {
    let home = TemporaryHome::new();
    let user_data = home.path(CHROME);
    home.create_folder(&format!("{CHROME}/Default/Network"));
    let gate = home.open_gate();
    fs::rename(&user_data, home.path("moved")).unwrap();
    let inside = home
        .create_folder(&format!("{CHROME}/Default/Cache"))
        .join("x");
    fs::rename(home.path("moved"), &inside).unwrap();
    for root in [&inside, &user_data, &home.dirs.home] {
        let outcome = gate.check(&describe_folder(&inside.join("Default/Network"), root));
        let is_refused = matches!(outcome, Err(Refusal::Protected { .. }));
        assert!(is_refused, "{}: {outcome:?}", root.display());
    }
}
