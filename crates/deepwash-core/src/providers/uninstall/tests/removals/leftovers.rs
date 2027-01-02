use std::path::Path;

use super::bundle_fixtures::{AGENT, Bundles, DATA, DRAW, HELPER, PROGRAM, SETTINGS, find_detail};
use super::flatpaks::{REFERENCE, prepare};
use crate::applications::Locked;
use crate::journal::Outcome;
use crate::model::{Method, Risk, Selection, Size, State, Target};

#[test]
fn each_leftover_is_offered_beside_its_application_and_never_selected() {
    let bundles = Bundles::new();
    let planted = bundles.plant_leftovers();
    let plan = bundles.scan();
    assert_eq!(plan.items.len(), 5);
    for (id, label, risk) in [
        (&planted[0], "Cache of Draw", Risk::Costly),
        (&planted[1], "Settings of Draw", Risk::Data),
        (&planted[2], "Data of Draw", Risk::Data),
        (&planted[3], "Background service of Draw", Risk::Costly),
    ] {
        let item = bundles.find_by_id(id);
        assert_eq!((item.label.as_str(), item.risk), (label, risk));
        assert!(!item.preselected && item.state == State::Available);
        assert_eq!(item.blocked_by, [bundles.identify()]);
        assert!(matches!(item.size, Size::Exact(_)), "{:?}", item.size);
        assert_eq!(find_detail(&item, "Path"), id);
        assert_ne!(find_detail(&item, "Holds"), "");
        let Target::Path { method, .. } = item.target else {
            panic!("{item:?}");
        };
        assert_eq!(method, Method::Trash);
    }
    let data = bundles.find_by_id(&planted[2]);
    let reasons: Vec<&str> = data.list_reasons_not_ticked().collect();
    assert!(reasons[0].contains("nowhere else"), "{reasons:?}");
    assert!(reasons.iter().any(|reason| reason.contains("another copy")));
    assert!(find_detail(&data, "Tied by").contains("com.acme.draw"));
}

#[test]
fn what_is_chosen_goes_to_the_trash_after_its_application_and_the_rest_stays() {
    let mut bundles = Bundles::new();
    bundles.workshop.sandbox = None;
    let [cache, settings, data, agent] = bundles.plant_leftovers();
    let draw = bundles.identify();
    let chosen = [data.clone(), draw.clone(), agent.clone(), cache.clone()];
    let applied = bundles.apply_all_of(&chosen, |_| {});
    for id in &chosen {
        assert_eq!(*applied.outcome(id), Outcome::Trashed, "{id}");
        let name = Path::new(id).file_name().unwrap();
        assert!(id == &draw || !Path::new(id).exists());
        let trash = bundles.in_the_trash();
        let trash = trash.parent().unwrap();
        assert!(id == &draw || trash.join(name).exists(), "{id}");
    }
    assert_eq!(applied.list_started()[0], draw);
    assert!(Path::new(&settings).exists());
}

#[test]
fn a_leftover_cannot_be_chosen_without_its_application() {
    let bundles = Bundles::new();
    let [cache, ..] = bundles.plant_leftovers();
    let plan = bundles.scan();
    let refused = Selection::default().apply_flags(&plan, &[cache], &[]);
    let refused = refused.unwrap_err().to_string();
    assert!(refused.contains("Draw"), "{refused}");
}

#[test]
fn an_application_that_stays_keeps_every_leftover() {
    let mut bundles = Bundles::new();
    bundles.workshop.sandbox = None;
    let planted = bundles.plant_leftovers();
    let all = [&[bundles.identify()][..], &planted].concat();
    let applied = bundles.apply_all_of(&all, |bundles| {
        bundles.installed.applications[0].version = Some("2.0".into());
    });
    for id in &planted {
        let why = applied.explain_skip(id);
        assert!(why.contains("must go first"), "{why}");
        assert!(Path::new(id).exists());
    }
}

#[test]
fn a_leftover_of_two_applications_waits_for_both() {
    let mut bundles = Bundles::new();
    bundles.workshop.home.create_file(&format!("{DATA}/file"));
    let beta = "Applications/Draw Beta.app";
    let program = format!("{beta}/Contents/MacOS/draw");
    bundles.workshop.home.create_file(&program);
    bundles.add("Draw Beta", "com.Acme.draw");
    let plan = bundles.scan();
    assert_eq!(plan.items.len(), 3);
    let data = bundles.workshop.home.path(DATA).display().to_string();
    let item = bundles.find_by_id(&data);
    assert_eq!(item.blocked_by.len(), 2);
    assert!(item.label.contains("Draw and Draw Beta"), "{}", item.label);
    let only_one = [bundles.identify(), data.clone()];
    let refused = Selection::default().apply_flags(&plan, &only_one, &[]);
    assert!(refused.unwrap_err().to_string().contains("Draw Beta"));
    let all = [&item.blocked_by[..], std::slice::from_ref(&data)].concat();
    let applied = bundles.apply_all_of(&all, |_| {});
    assert_eq!(applied.report.trashed, 3, "{:?}", applied.outcomes);
}

#[test]
fn a_second_application_that_cannot_go_keeps_what_both_use() {
    let mut bundles = Bundles::new();
    bundles.workshop.home.create_file(&format!("{DATA}/file"));
    bundles
        .workshop
        .home
        .create_folder("Applications/Draw Beta.app");
    bundles.add("Draw Beta", "com.acme.draw").locked = Some(Locked::OtherOwner);
    assert_eq!(bundles.scan().items.len(), 2);
    let alone = bundles.find("Draw");
    let alone = find_detail(&alone, "Left alone");
    assert!(alone.contains("'Draw Beta' is installed too"), "{alone}");
}

#[test]
fn an_application_that_cannot_go_names_its_places() {
    let mut bundles = Bundles::new();
    bundles.workshop.home.create_file(SETTINGS);
    let settings = bundles.workshop.home.path(SETTINGS);
    let locked = [None, Some(Locked::OtherOwner)];
    let reasons = ["cannot go", "still there"];
    bundles
        .workshop
        .home
        .create_folder(&format!("{DRAW}/Contents/Library/LaunchDaemons"));
    for (locked, reason) in locked.into_iter().zip(reasons) {
        bundles.installed.applications[0].locked = locked;
        let plan = bundles.scan();
        assert_eq!(plan.items.len(), 1);
        let alone = find_detail(&plan.items[0], "Left alone");
        assert!(alone.contains(settings.to_str().unwrap()), "{alone}");
        assert!(alone.contains(reason), "{alone}");
    }
}

#[test]
fn an_agent_with_another_label_may_be_written_by_a_person() {
    let bundles = Bundles::new();
    bundles.write_agent(AGENT, "my.own.start", PROGRAM);
    let agent = bundles.workshop.home.path(AGENT).display().to_string();
    let item = bundles.find_by_id(&agent);
    assert_eq!(item.risk, Risk::Data);
    assert_eq!(find_detail(&item, "Label"), "my.own.start");
    let mut reasons = item.list_reasons_not_ticked();
    assert!(reasons.any(|reason| reason.contains("a person may have written it")));
    bundles.write_agent(AGENT, "com.acme.draw.agent", HELPER);
    assert_eq!(bundles.find_by_id(&agent).risk, Risk::Costly);
}

#[test]
fn a_cache_inside_the_data_goes_with_it_or_keeps_it() {
    let mut removals = prepare(".local/share/flatpak");
    let flatpak =
        "echo done >> order; : > installed; /bin/rm -r \"$FLATPAK_USER_DIR/app/${5#app/}\"";
    removals.system.add_user_program("flatpak", flatpak);
    let home = &removals.workshop.home;
    let cache = home.create_file(".var/app/org.acme.Draw/cache/file");
    let cache = cache.parent().unwrap().display().to_string();
    let data = home.path(".var/app/org.acme.Draw").display().to_string();
    removals.workshop.plan = removals.scan();
    let plan = &removals.workshop.plan;
    assert_eq!(plan.items.len(), 3, "{plan:?}");
    let application = removals.identify(REFERENCE);
    let without_the_cache = [application.clone(), data.clone()];
    let refused = Selection::default().apply_flags(plan, &without_the_cache, &[]);
    assert!(refused.unwrap_err().to_string().contains("cache"));
    let cache_of = removals.find("Cache of org.acme.Draw/x86_64/stable");
    assert_eq!(cache_of.id, cache);
    let names = [
        REFERENCE,
        "Cache of org.acme.Draw/x86_64/stable",
        "Data of org.acme.Draw/x86_64/stable",
    ];
    let applied = removals.apply_plan(&names);
    assert_eq!(applied.list_started(), [&application, &data]);
    assert_eq!(*applied.outcome(&data), Outcome::Trashed);
    assert!(applied.explain_skip(&cache).contains("it is inside"));
}
