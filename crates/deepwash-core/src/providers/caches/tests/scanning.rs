use std::fs;

use super::fixtures::{TOOL, Workshop, list_reasons, set_age};
use crate::model::{
    CancelToken, Method, Provider, ProviderError, Risk, ScanEvent, Size, State, Target, Tool,
    Weight,
};

#[test]
fn a_cache_is_listed_then_sized() {
    let workshop = Workshop::new(&[("tool", TOOL)]);
    workshop.write(".cache/tool/deep/entry");
    assert_eq!(workshop.caches().tool(), Tool::Clean);
    let item = workshop.find_only();
    let path = workshop.path(".cache/tool");
    assert_eq!(item.id, path.to_str().unwrap());
    assert_eq!(item.tool, Tool::Clean);
    assert_eq!(item.group, "Cache of tool");
    assert_eq!(item.label, item.id);
    assert_eq!(item.risk, Risk::Safe);
    assert_eq!(item.state, State::Available);
    assert!(item.preselected);
    assert!(item.last_used.is_some());
    assert!(matches!(item.size, Size::Exact(bytes) | Size::Estimated(bytes) if bytes > 0));
    let details = [("Rule", "tool"), ("Family", "dev")];
    let details = details.map(|(key, value)| (key.to_string(), value.to_string()));
    assert_eq!(item.details, details);
    let Target::Path { root, method, .. } = &item.target else {
        panic!("{item:?}");
    };
    assert_eq!(*root, workshop.path(".cache"));
    assert_eq!(*method, Method::Delete);
    workshop.ask_guard(&item).unwrap();
}

#[test]
fn a_missing_place_is_not_listed_and_gives_no_note() {
    let workshop = Workshop::new(&[
        ("tool", TOOL),
        ("deep", "paths.linux = ['~/.deep/cache/*/one']"),
        ("below-a-file", "paths.linux = ['~/.file/cache']"),
    ]);
    workshop.write(".file");
    let plan = workshop.scan();
    assert!(plan.items.is_empty(), "{plan:?}");
    assert!(plan.notes.is_empty(), "{:?}", plan.notes);
    assert!(!plan.is_incomplete);
}

#[test]
fn a_rule_of_another_system_finds_nothing() {
    let workshop = Workshop::new(&[("tool", "paths.macos = ['~/.cache/tool']")]);
    workshop.write(".cache/tool/entry");
    assert!(workshop.list_found().is_empty());
}

#[test]
fn a_costly_or_data_rule_gives_its_caution_and_is_not_ticked() {
    for (risk, expected, weight) in [
        ("costly", Risk::Costly, Weight::Lasting),
        ("data", Risk::Data, Weight::OnlyCopy),
    ] {
        let rule = format!("{TOOL}\nrisk = '{risk}'\ncaution = 'It takes an hour'");
        let workshop = Workshop::new(&[("tool", &rule)]);
        workshop.write(".cache/tool/entry");
        let item = workshop.find_only();
        assert!(!item.preselected);
        assert_eq!(item.risk, expected);
        assert_eq!(item.reasons_not_ticked.len(), 1);
        assert_eq!(item.reasons_not_ticked[0].text, "It takes an hour");
        assert_eq!(item.reasons_not_ticked[0].weight, weight);
        workshop.ask_guard(&item).unwrap();
    }
}

#[test]
fn a_cache_changed_since_min_age_is_listed_unticked() {
    let workshop = Workshop::new(&[("tool", &format!("{TOOL}\nmin_age_days = 10"))]);
    let file = workshop.write(".cache/tool/entry");
    assert!(workshop.find_only().preselected);
    set_age(&file, 5);
    let item = workshop.find_only();
    assert!(!item.preselected);
    assert_eq!(item.state, State::Available);
    assert_eq!(list_reasons(&item), ["it changed in the last 10 days"]);
    assert_eq!(item.reasons_not_ticked[0].weight, Weight::Passing);
    fs::remove_file(file).unwrap();
    let item = workshop.find_only();
    assert!(!item.preselected);
    assert!(
        list_reasons(&item)[0].contains("age is not known"),
        "{item:?}"
    );
}

#[test]
fn a_cache_used_a_moment_ago_is_ticked_when_its_rule_has_no_age() {
    let workshop = Workshop::new(&[("tool", TOOL)]);
    let file = workshop.write(".cache/tool/entry");
    set_age(&file, 0);
    assert!(workshop.find_only().preselected);
    fs::remove_file(file).unwrap();
    assert!(workshop.find_only().preselected);
}

#[test]
fn cancel_stops_the_scan() {
    let workshop = Workshop::new(&[("tool", TOOL)]);
    workshop.write(".cache/tool/entry");
    let cancel = CancelToken::new();
    cancel.cancel();
    let (result, plan) = workshop.try_to_scan(&cancel);
    assert_eq!(result, Err(ProviderError::Cancelled));
    assert!(plan.items.iter().all(|item| !item.preselected));
    assert!(workshop.disk.looked_at.lock().unwrap().is_empty());
}

#[test]
fn cancel_is_read_between_two_matches() {
    let mut workshop = Workshop::new(&[("tool", "paths.linux = ['~/.tool/*']")]);
    for number in 0..100 {
        workshop.write(&format!(".tool/{number}/entry"));
    }
    let item = workshop.find(&workshop.scan(), ".tool/50");
    let cancel = CancelToken::new();
    workshop.disk.looked_at.lock().unwrap().clear();
    workshop.disk.cancels_after = Some((20, cancel.clone()));
    let (result, plan) = workshop.try_to_scan(&cancel);
    assert_eq!(result, Err(ProviderError::Cancelled));
    assert!(plan.items.is_empty());
    assert!(workshop.disk.looked_at.lock().unwrap().len() < 30);
    workshop.disk.cancels_after = None;
    workshop.ask_guard(&item).unwrap();
}

#[test]
fn a_folder_is_listed_once_for_all_the_patterns_that_need_it() {
    let workshop = Workshop::new(&[
        (
            "browser",
            "paths.linux = ['~/.tool/*/Cache', '~/.tool/*/Code Cache']",
        ),
        ("other", "paths.linux = ['~/.tool/*/GPUCache']"),
    ]);
    workshop.write(".tool/Default/Cache/entry");
    workshop.write(".tool/Default/Code Cache/entry");
    workshop.write(".tool/Default/GPUCache/entry");
    assert_eq!(workshop.scan().items.len(), 3);
    assert_eq!(
        *workshop.disk.listed.lock().unwrap(),
        [workshop.path(".tool")]
    );
}

#[test]
fn the_label_is_the_whole_path_and_the_root_the_fixed_part() {
    let workshop = Workshop::new(&[("browser", "paths.linux = ['~/.config/web/*/Code Cache']")]);
    workshop.write(".config/web/Profile 1/Code Cache/entry");
    let item = workshop.find_only();
    let path = workshop.path(".config/web/Profile 1/Code Cache");
    assert_eq!(item.label, path.to_str().unwrap());
    let Target::Path { root, .. } = &item.target else {
        panic!("{item:?}");
    };
    assert_eq!(*root, workshop.path(".config/web"));
}

#[test]
fn the_real_scan_starts_from_the_variables_and_programs_of_the_system() {
    let workshop = Workshop::new(&[("made-up", "paths.linux = ['~/.made-up-by-deepwash/x']")]);
    let (sender, receiver) = std::sync::mpsc::channel();
    let result = workshop.caches().scan(&CancelToken::new(), &sender);
    drop(sender);
    assert_eq!(result, Ok(()));
    let of_the_made_up_home = receiver.iter().filter(|event| match event {
        ScanEvent::Item(item) => item.find_path().unwrap().starts_with(workshop.outside("")),
        _ => true,
    });
    assert_eq!(of_the_made_up_home.count(), 0);
}
