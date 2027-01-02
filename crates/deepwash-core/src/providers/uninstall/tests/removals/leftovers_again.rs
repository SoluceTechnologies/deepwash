use std::fs;
use std::path::Path;

use super::bundle_fixtures::{AGENT, Bundles, DATA, DRAW, HELPER, SETTINGS};
use crate::applications::{Application, Identifier, Locked, Source};
use crate::model::Item;
use crate::safety::Guard;

fn prepare() -> (Bundles, [Item; 4]) {
    let bundles = Bundles::new();
    let planted = bundles.plant_leftovers();
    let items = planted.map(|id| bundles.find_by_id(&id));
    (bundles, items)
}

fn remove_the_application(bundles: &Bundles) {
    let place = bundles.workshop.home.path(DRAW);
    fs::rename(place, bundles.workshop.home.path("elsewhere")).unwrap();
}

#[test]
fn an_application_that_is_there_keeps_its_leftovers_and_a_gone_one_gives_them() {
    let (bundles, items) = prepare();
    for item in &items {
        let why = bundles.view().still_ok(item).unwrap_err();
        assert!(why.contains("'Draw' is still installed"), "{why}");
    }
    remove_the_application(&bundles);
    for item in &items {
        assert_eq!(bundles.view().still_ok(item), Ok(()), "{}", item.label);
    }
    let place = bundles.workshop.home.path(DRAW);
    fs::rename(bundles.workshop.home.path("elsewhere"), place).unwrap();
    for item in &items {
        assert!(bundles.view().still_ok(item).is_err(), "{}", item.label);
    }
}

#[test]
fn an_application_that_came_back_elsewhere_or_hides_in_another_one_keeps_them() {
    let (mut bundles, items) = prepare();
    remove_the_application(&bundles);
    let place = bundles.workshop.home.create_folder("Applications/Copy.app");
    bundles.add("Copy", "com.acme.draw").place = Some(place);
    for item in &items {
        let why = bundles.view().still_ok(item).unwrap_err();
        assert!(why.contains("Copy"), "{}: {why}", item.label);
    }
    let helper = bundles.installed.applications.pop().unwrap();
    bundles.installed.others.push(Application {
        locked: Some(Locked::NoUninstaller),
        ..helper
    });
    for item in &items {
        assert!(bundles.view().still_ok(item).is_err(), "{}", item.label);
    }
}

#[test]
fn a_list_that_is_no_longer_whole_keeps_settings_and_data() {
    let (bundles, [cache, settings, data, _]) = prepare();
    remove_the_application(&bundles);
    let mut view = bundles.view();
    view.known.as_mut().unwrap().readable_traces.clear();
    for item in [settings, data] {
        let why = view.still_ok(&item).unwrap_err();
        assert!(why.contains("not complete"), "{why}");
    }
    assert_eq!(view.still_ok(&cache), Ok(()));
}

#[test]
fn what_was_replaced_since_it_was_shown_stays() {
    let (bundles, [_, settings, ..]) = prepare();
    remove_the_application(&bundles);
    let place = bundles.workshop.home.path(SETTINGS);
    fs::rename(&place, bundles.workshop.home.path("old")).unwrap();
    assert!(bundles.view().still_ok(&settings).is_err());
    bundles.workshop.home.create_file(SETTINGS);
    let why = bundles.view().still_ok(&settings).unwrap_err();
    assert!(why.contains("no longer what was shown"), "{why}");
}

#[test]
fn another_kind_or_another_application_than_the_shown_ones_is_refused() {
    let (bundles, [cache, settings, data, _]) = prepare();
    remove_the_application(&bundles);
    let of_nobody = Item {
        blocked_by: vec!["application:apt:draw".into()],
        ..data.clone()
    };
    let of_another = Item {
        blocked_by: vec!["application:bundle:com.acme.notes@/Applications/Notes.app".into()],
        ..data.clone()
    };
    let of_another_kind = Item {
        details: settings.details.clone(),
        ..data.clone()
    };
    let at_another_place = Item {
        target: cache.target.clone(),
        ..data
    };
    for item in [of_nobody, of_another, of_another_kind, at_another_place] {
        assert!(bundles.view().still_ok(&item).is_err(), "{item:?}");
    }
}

#[test]
fn an_agent_goes_only_with_its_label_and_its_program_and_without_an_owner() {
    let (mut bundles, [.., agent]) = prepare();
    remove_the_application(&bundles);
    for (label, program, goes) in [
        ("com.acme.draw.agent", HELPER, true),
        ("com.acme.draw.other", HELPER, false),
        ("com.acme.draw.agent", "Applications/Draw.app/other", false),
        (
            "com.acme.draw.agent",
            "elsewhere/Contents/MacOS/helper",
            false,
        ),
    ] {
        let file = bundles.workshop.home.path(AGENT);
        let content = fs::read_to_string(&file).unwrap();
        bundles.write_agent("new.plist", label, program);
        let new = bundles.workshop.home.path("new.plist");
        fs::write(&file, fs::read(new).unwrap()).unwrap();
        let answer = bundles.view().still_ok(&agent);
        assert_eq!(answer.is_ok(), goes, "{label} {program}: {answer:?}");
        fs::write(&file, content).unwrap();
    }
    let place = bundles
        .workshop
        .home
        .create_folder("Applications/Agent.app");
    bundles.add("Agent", "com.acme.draw.agent").place = Some(place);
    let why = bundles.view().still_ok(&agent).unwrap_err();
    assert!(why.contains("belongs to 'Agent'"), "{why}");
}

#[test]
fn what_appears_during_the_removal_is_named_and_what_was_shown_is_not() {
    let mut bundles = Bundles::new();
    bundles.workshop.home.create_file(SETTINGS);
    bundles.installed.others.push(Application {
        identifiers: vec![Identifier::BundleId("org.other".into())],
        ..Application::new(Source::Bundle, "Other".into())
    });
    let plan = bundles.scan();
    let gone = [bundles.identify(), "application:apt:draw".into()];
    let list = |bundles: &Bundles| {
        let mut named = Vec::new();
        bundles.view().look(|computer| {
            named = computer.list_what_was_not_shown(&plan, &gone);
        });
        named
    };
    let data = bundles.workshop.home.create_file(&format!("{DATA}/file"));
    let data = data.parent().map(Path::to_path_buf).unwrap();
    assert!(list(&bundles).is_empty());
    remove_the_application(&bundles);
    assert_eq!(list(&bundles), [data]);
}
