use std::fs;

use super::bundle_fixtures::{AGENT, Bundles, HELPER, PROGRAM, Started, find_detail};
use crate::exec::Trash;
use crate::journal::Outcome;
use crate::model::{Item, Size, State};
use crate::safety::Guard;

#[test]
fn a_service_of_the_bundle_is_a_part_of_its_removal_and_no_choice_of_its_own() {
    let bundles = Bundles::new();
    bundles.write_agent(AGENT, "com.acme.draw.agent", HELPER);
    let file = bundles.workshop.home.path(AGENT);
    let (draw, agent) = (
        &bundles.find("Draw"),
        bundles.find("Background service of Draw"),
    );
    let [service] = &draw.stops_first[..] else {
        panic!("{draw:?}");
    };
    let words = service.target.find_command_line().unwrap();
    let account = rustix::process::geteuid().as_raw();
    assert!(words[0].ends_with("launchctl"), "{words:?}");
    assert_eq!(
        words[1..],
        [
            "bootout".to_string(),
            format!("gui/{account}/com.acme.draw.agent")
        ]
    );
    let first = find_detail(draw, "Stops first");
    assert!(first.contains("launchctl bootout gui/"), "{first}");
    let stays = find_detail(draw, "What stays");
    assert!(!stays.contains("LaunchAgents"), "{stays}");
    assert_eq!(agent.id, file.to_str().unwrap());
    let view = bundles.view();
    assert_eq!(view.still_ok(service), Ok(()));
    assert_eq!(view.still_ok(draw), Ok(()));
    bundles.write_agent(AGENT, "com.acme.draw.other", HELPER);
    for item in [service, draw] {
        assert!(view.still_ok(item).is_err(), "{}", item.id);
    }
}

#[test]
fn a_service_is_stopped_and_then_its_bundle_goes() {
    let mut bundles = Bundles::new();
    bundles.workshop.sandbox = None;
    bundles.write_agent(AGENT, "com.acme.draw.agent", HELPER);
    let applied = bundles.apply(|_| {});
    assert_eq!(*applied.outcome(&bundles.identify()), Outcome::Trashed);
    let order = bundles.system.read("order");
    assert!(order.starts_with("bootout gui/"), "{order}");
    assert!(bundles.in_the_trash().exists());
}

#[test]
fn a_service_that_cannot_be_stopped_keeps_the_bundle() {
    let mut bundles = Bundles::new();
    bundles.workshop.sandbox = None;
    bundles.write_agent(AGENT, "com.acme.draw.agent", HELPER);
    let launchctl = "echo 'Operation not permitted' >&2; exit 1";
    bundles.system.add_user_program("launchctl", launchctl);
    let applied = bundles.apply(|_| {});
    let why = applied.explain_failure(&bundles.identify());
    for part in [
        "Operation not permitted",
        "The application stays",
        "com.acme.draw.agent",
    ] {
        assert!(why.contains(part), "{why}");
    }
    assert_eq!(applied.outcomes[&bundles.identify()].1, Size::Exact(0));
    assert!(!why.contains("next login"), "{why}");
    assert!(bundles.workshop.home.path(PROGRAM).exists());
}

#[test]
fn a_service_whose_name_could_mean_another_one_is_not_stopped() {
    for (label, other) in [
        ("com.apple.made-up", None),
        ("com.acme.draw agent", None),
        ("com.acme.draw/agent", None),
        ("-k", None),
        (
            "com.acme.agent",
            Some("home/Library/LaunchAgents/other.plist"),
        ),
        (
            "com.acme.agent",
            Some("system/Library/LaunchAgents/other.plist"),
        ),
    ] {
        let bundles = Bundles::new();
        bundles.write_agent(AGENT, label, HELPER);
        if let Some(other) = other {
            let outer = bundles.workshop.home.outer_folder().to_path_buf();
            let other = outer.join(other);
            fs::create_dir_all(other.parent().unwrap()).unwrap();
            let same = bundles.workshop.home.path(AGENT);
            let text = fs::read_to_string(same).unwrap();
            fs::write(other, text.replace(HELPER, "elsewhere")).unwrap();
        }
        assert!(bundles.find("Draw").stops_first.is_empty(), "{label}");
    }
}

#[test]
fn an_agent_file_that_cannot_be_read_makes_every_label_uncertain() {
    let bundles = Bundles::new();
    bundles.write_agent(AGENT, "com.acme.draw.agent", HELPER);
    assert_eq!(bundles.find("Draw").stops_first.len(), 1);
    let damaged = "Library/LaunchAgents/damaged.plist";
    let damaged = bundles.workshop.home.create_file(damaged);
    fs::write(damaged, "no list at all").unwrap();
    assert!(bundles.find("Draw").stops_first.is_empty());
}

#[test]
fn the_files_of_the_system_that_start_a_bundle_are_named_as_staying() {
    let bundles = Bundles::new();
    let program = bundles.workshop.home.path(HELPER);
    for folder in ["LaunchAgents", "LaunchDaemons"] {
        let file = format!("Library/{folder}/com.acme.draw.plist");
        let file = bundles.system.in_root(&file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let content = format!(
            "<plist version=\"1.0\"><dict><key>Label</key><string>com.acme.draw</string>\
             <key>Program</key><string>{}</string></dict></plist>",
            program.display()
        );
        fs::write(&file, content).unwrap();
        let draw = bundles.find("Draw");
        let stays = find_detail(&draw, "What stays");
        assert!(stays.contains(file.to_str().unwrap()), "{stays}");
        assert!(stays.contains("PrivilegedHelperTools"));
    }
}

#[test]
fn an_open_application_is_never_ended_by_stopping_its_service() {
    for program_of_the_service in [PROGRAM, HELPER] {
        let bundles = Bundles::new();
        bundles.write_agent(AGENT, "com.acme.draw.agent", program_of_the_service);
        let closed = bundles.find("Draw");
        let open = Started::run(&bundles, PROGRAM);
        let why = bundles.explain("Draw");
        assert!(
            why.contains("is running") && why.contains("Login Items"),
            "{why}"
        );
        for item in closed.stops_first.iter().chain([&closed]) {
            let refused = bundles.view().still_ok(item).unwrap_err();
            assert!(refused.contains("is running"), "{refused}");
        }
        drop(open);
        assert_eq!(bundles.explain("Draw"), "");
    }
}

#[test]
fn a_service_may_run_before_the_removal_and_must_have_ended_for_the_bundle() {
    let bundles = Bundles::new();
    let helper = Started::run(&bundles, HELPER);
    let why = bundles.explain("Draw");
    assert!(why.contains("is running"), "{why}");
    bundles.write_agent(AGENT, "com.acme.draw.agent", HELPER);
    let draw = bundles.find("Draw");
    assert_eq!(draw.state, State::Available);
    assert_eq!(bundles.view().still_ok(&draw), Ok(()));
    let without_services = Item {
        stops_first: Vec::new(),
        ..draw
    };
    let refused = bundles.view().still_ok(&without_services).unwrap_err();
    assert!(refused.contains("did not end"), "{refused}");
    let ending = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        drop(helper);
    });
    assert_eq!(bundles.view().still_ok(&without_services), Ok(()));
    ending.join().unwrap();
}

#[test]
fn a_bundle_without_the_name_of_its_program_leaves_nothing_out() {
    let bundles = Bundles::new();
    bundles.write_agent(AGENT, "com.acme.draw.agent", HELPER);
    let information = "Applications/Draw.app/Contents/Info.plist";
    fs::write(bundles.workshop.home.path(information), "").unwrap();
    let _helper = Started::run(&bundles, HELPER);
    let why = bundles.explain("Draw");
    assert!(why.contains("is running"), "{why}");
}
#[test]
fn what_was_stopped_is_named_when_the_bundle_stays() {
    let mut bundles = Bundles::new();
    bundles.workshop.sandbox = None;
    bundles.workshop.trash = Trash::closed();
    bundles.write_agent(AGENT, "com.acme.draw.agent", HELPER);
    let applied = bundles.apply(|_| {});
    let why = applied.explain_skip(&bundles.identify());
    for part in [
        "Trash",
        "Stopped before that: com.acme.draw.agent",
        "next login",
    ] {
        assert!(why.contains(part), "{why}");
    }
    assert!(bundles.workshop.home.path(PROGRAM).exists());
}
