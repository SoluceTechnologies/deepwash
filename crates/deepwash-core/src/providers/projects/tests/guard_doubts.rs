use std::fs;

use super::fixtures::{Workshop, set_age};
use super::records::NPM_PROJECT;
use crate::model::{Filters, Item, Risk, Weight};
use crate::providers::ProjectGuard;
use crate::safety::Guard;

fn write_repository(workshop: &Workshop) {
    workshop.write("app/package.json");
    workshop.write("app/package-lock.json");
    workshop.write("app/dist/bundle.js");
    workshop.write("app/.next/cache/page.html");
    workshop.write_text("app/node_modules/.package-lock.json", NPM_PROJECT);
    workshop.write("app/node_modules/left/index.js");
    workshop.start_repository("app", "dist\n.next\nnode_modules\n");
}

fn find_ticked(workshop: &Workshop, relative: &str) -> Item {
    let item = workshop.scan().get(workshop, relative).clone();
    assert!(item.preselected, "{relative} is not ticked");
    workshop.ask_guard(&item).unwrap();
    item
}

fn assert_only_refused_when_ticked(workshop: &Workshop, item: &Item, expected: &str) {
    let refusal = workshop.ask_guard(item);
    assert!(refusal.is_err(), "{} is accepted", item.label);
    let refusal = refusal.unwrap_err();
    assert!(refusal.contains(expected), "{refusal}");
    let ticked_by_hand = Item {
        preselected: false,
        ..item.clone()
    };
    workshop.ask_guard(&ticked_by_hand).unwrap();
}

fn assert_refused_unless_shown_as_data(workshop: &Workshop, item: &Item, expected: &str) {
    for preselected in [true, false] {
        for risk in [Risk::Safe, Risk::Costly] {
            let item = Item {
                preselected,
                risk,
                ..item.clone()
            };
            let refusal = workshop.ask_guard(&item).unwrap_err();
            assert!(refusal.contains(expected), "{refusal}");
        }
    }
    let shown_as_data = Item {
        preselected: false,
        risk: Risk::Data,
        ..item.clone()
    };
    workshop.ask_guard(&shown_as_data).unwrap();
}

#[test]
fn a_repository_that_went_away_refuses_what_it_vouched_for() {
    let workshop = Workshop::new();
    write_repository(&workshop);
    let item = find_ticked(&workshop, "app/dist");
    fs::rename(workshop.path("app/.git"), workshop.path("moved")).unwrap();
    assert_refused_unless_shown_as_data(&workshop, &item, "not in a Git repository");
}

#[test]
fn a_repository_created_deep_inside_refuses_the_removal() {
    let workshop = Workshop::new();
    write_repository(&workshop);
    let item = find_ticked(&workshop, "app/.next");
    workshop.write("app/.next/cache/work/notes.txt");
    workshop.start_repository("app/.next/cache/work", "");
    workshop.git("app/.next/cache/work", &["add", "notes.txt"]);
    set_age(&workshop.path("app/.next/cache/work/.git/index"), 30);
    let refusal = workshop.ask_guard(&item);
    assert!(refusal.is_err(), "the repository would be removed");
}

#[test]
fn output_written_meanwhile_refuses_the_removal() {
    let workshop = Workshop::new();
    write_repository(&workshop);
    let item = find_ticked(&workshop, "app/.next");
    set_age(&workshop.write("app/.next/cache/new.html"), 6);
    assert_only_refused_when_ticked(&workshop, &item, "last 7 days");
}

#[test]
fn the_filters_of_the_run_are_asked_again_for_every_item() {
    let workshop = Workshop::new();
    write_repository(&workshop);
    let large = workshop.write_text("app/.next/large", &"x".repeat(1_000_000));
    let ticked = find_ticked(&workshop, "app/.next");
    let ask = |filters: Filters| {
        let guard = ProjectGuard {
            filters,
            ..workshop.guard()
        };
        [true, false].map(|preselected| {
            let item = Item {
                preselected,
                ..ticked.clone()
            };
            guard.still_ok(&item).map_err(|reason| {
                assert!(reason.contains("no longer passes"), "{reason}");
            })
        })
    };
    let by_age = Filters {
        older_than: Some(25),
        ..Filters::default()
    };
    let by_size = Filters {
        min_size: Some(500_000),
        ..Filters::default()
    };
    assert_eq!(ask(by_age), [Ok(()), Ok(())]);
    assert_eq!(ask(by_size), [Ok(()), Ok(())]);
    set_age(&large, 20);
    assert_eq!(ask(by_age), [Err(()), Err(())]);
    workshop.write_text("app/.next/large", "x");
    assert_eq!(ask(by_size), [Err(()), Err(())]);
}

#[test]
fn a_package_changed_meanwhile_refuses_the_removal() {
    let workshop = Workshop::new();
    write_repository(&workshop);
    set_age(&workshop.path("app/node_modules/.package-lock.json"), 25);
    let item = find_ticked(&workshop, "app/node_modules");
    set_age(&workshop.path("app/node_modules/left/index.js"), 20);
    assert_refused_unless_shown_as_data(&workshop, &item, "after the last install");
}

#[test]
fn a_folder_no_longer_ignored_refuses_the_removal_of_every_row() {
    let workshop = Workshop::new();
    write_repository(&workshop);
    let item = find_ticked(&workshop, "app/.next");
    workshop.write_text("app/.gitignore", "dist\n");
    assert_refused_unless_shown_as_data(&workshop, &item, "neither tracks nor ignores");
}

#[cfg(unix)]
#[test]
fn a_part_that_became_unreadable_refuses_the_removal() {
    use std::fs::{Permissions, set_permissions};
    use std::os::unix::fs::PermissionsExt;

    use crate::safety::tests::fixtures::report_not_run;

    let workshop = Workshop::new();
    write_repository(&workshop);
    let item = find_ticked(&workshop, "app/.next");
    let closed = workshop.path("app/.next/cache");
    set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();
    let is_administrator = fs::read_dir(&closed).is_ok();
    let refusal = workshop.ask_guard(&item);
    set_permissions(&closed, Permissions::from_mode(0o755)).unwrap();
    if is_administrator {
        return report_not_run("permissions do not apply to the administrator");
    }
    assert!(
        refusal.is_err(),
        "a part that nobody could read is accepted"
    );
}

#[test]
fn a_filter_does_not_bring_back_a_doubt_that_the_person_saw() {
    let workshop = Workshop::new();
    workshop.write("app/package.json");
    workshop.write("app/dist/bundle.js");
    let found = workshop.scan();
    let shown_as_data = found.get(&workshop, "app/dist");
    assert_eq!(shown_as_data.risk, Risk::Data);
    let guard = ProjectGuard {
        filters: Filters {
            min_size: Some(1),
            ..Filters::default()
        },
        ..workshop.guard()
    };
    guard.still_ok(shown_as_data).unwrap();
}

#[test]
fn each_doubt_says_what_it_weighs() {
    let workshop = Workshop::new();
    workshop.write("cloud/terragrunt.hcl");
    workshop.write("cloud/.terragrunt-cache/state");
    workshop.write("php/composer.json");
    workshop.write("php/composer.lock");
    workshop.write("php/vendor/package/file.php");
    workshop.write("web/package.json");
    workshop.write("web/node_modules/left/index.js");
    workshop.write("rust/Cargo.toml");
    set_age(&workshop.write("rust/target/output"), 1);
    let found = workshop.scan();
    for (place, weight) in [
        ("cloud/.terragrunt-cache", Weight::OnlyCopy),
        ("php/vendor", Weight::Lasting),
        ("web/node_modules", Weight::Lasting),
        ("rust/target", Weight::Passing),
    ] {
        let reasons = &found.get(&workshop, place).reasons_not_ticked;
        assert_eq!(reasons[0].weight, weight, "{place}: {reasons:?}");
    }
}
