use std::path::PathBuf;
use std::time::Duration;

use deepwash_core::exec::{ApplyEvent, Report};
use deepwash_core::journal::Outcome;
use deepwash_core::model::{
    Item, OwnerCommand, Risk, ScanEvent, Size, State, Target, Tool, Weight, WhyNotTicked,
};
use deepwash_core::providers::{ANSWER, CHANGES, FOUND, SHOWS_MORE, SOURCE, WHY};
use ratatui::crossterm::event::KeyCode;

use super::caches::list_caches;
use super::person::Person;
use super::recorded::compare;
use crate::tui::message::{Effect, Message, Screen, Stage};

const SIZES: [(u16, u16); 4] = [(140, 40), (100, 30), (70, 24), (60, 16)];
const TYPES: &str = "/home/zoe/.local/share/mime";

struct Told {
    id: &'static str,
    name: &'static str,
    need: &'static str,
    answer: &'static str,
    why: &'static str,
}

fn describe(told: &Told, more: &[(&str, &str)], group: &str, target: Target) -> Item {
    let shared = [("Need", told.need), (ANSWER, told.answer), (WHY, told.why)];
    let source = (SOURCE, "https://docs.example/page");
    let details = shared.iter().chain(more).chain([&source]);
    Item {
        id: told.id.into(),
        tool: Tool::Optimize,
        group: group.into(),
        label: told.name.into(),
        details: details
            .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
            .collect(),
        reasons_not_ticked: Vec::new(),
        target,
        size: Size::Exact(0),
        risk: Risk::Safe,
        preselected: false,
        state: State::Available,
        last_used: None,
        blocked_by: Vec::new(),
    }
}

fn run(command: OwnerCommand, line: &str, place: Option<&str>) -> Target {
    Target::Owner {
        command,
        command_line: line.split(' ').map(str::to_string).collect(),
        passed_on: Vec::new(),
        extra: Vec::new(),
        place: place.map(PathBuf::from),
        also_changes: Vec::new(),
        shown: None,
    }
}

fn list_tasks() -> Vec<Item> {
    let group = "Deepwash can do this";
    let types = Told {
        id: "file-types",
        name: "Renew the list of file types",
        need: "needed",
        answer: "File types were added after the list was written",
        why: "A file type was added. Programs do not know it before this list is written again",
    };
    let line = format!("/usr/bin/update-mime-database {TYPES}");
    let changes = "Writes the files of ~/.local/share/mime again, from the types that you or your programs added there";
    let target = run(OwnerCommand::UpdateFileTypes, &line, Some(TYPES));
    let mut types = describe(&types, &[(CHANGES, changes)], group, target);
    types.preselected = true;
    let names = Told {
        id: "dns-cache",
        name: "Forget stored addresses of web sites",
        need: "on_request",
        answer: "Nothing on this computer tells whether it is needed",
        why: "Only useful when a site does not open, or opens the wrong page, since its address changed",
    };
    let line = "sudo /usr/bin/resolvectl flush-caches";
    let changes = "The computer asks again for the address of each site that you open";
    let target = run(OwnerCommand::ForgetNames, line, None);
    let mut names = describe(&names, &[(CHANGES, changes)], group, target);
    names.reasons_not_ticked = vec![
        WhyNotTicked::new("only useful when a site does not open", Weight::Lasting),
        WhyNotTicked::new("it needs the rights of the administrator", Weight::Passing),
    ];
    let answer = "Each application is in this list with its file types";
    let applications = Told {
        id: "applications-for-file-types",
        name: "Renew the list of apps for file types",
        need: "not_needed",
        answer,
        why: "An application that is not in this list is not offered when you open a file that it can read",
    };
    let nothing = Target::Report {
        shows_more: String::new(),
    };
    let mut applications = describe(&applications, &[(CHANGES, "Writes a list")], group, nothing);
    applications.state = State::Skipped(answer.into());
    vec![types, names, applications]
}

fn list_reports() -> Vec<Item> {
    let describe_report = |told: Told, found: Option<&str>, shows_more: &str| {
        let target = Target::Report {
            shows_more: shows_more.into(),
        };
        let mut more = vec![(SHOWS_MORE, shows_more)];
        more.extend(found.map(|found| (FOUND, found)));
        let group = "Only you can decide about this";
        let mut report = describe(&told, &more, group, target);
        report.state = State::Skipped(told.answer.into());
        report
    };
    let services = Told {
        id: "failed-services",
        name: "Background services that failed",
        need: "needed",
        answer: "2 services have failed",
        why: "A background service works for the whole computer, such as the one for printing. One that failed does not do its work",
    };
    let settings = Told {
        id: "waiting-configuration-files",
        name: "New settings that wait for your decision",
        need: "not_needed",
        answer: "No new settings file waits below /etc",
        why: "An update brought new settings for a program and kept yours",
    };
    vec![
        describe_report(
            services,
            Some("acme-print.service, acme-sync.service"),
            "systemctl list-units --failed",
        ),
        describe_report(settings, None, "find /etc -name '*.dpkg-dist'"),
    ]
}

fn list_everything() -> Vec<Item> {
    list_tasks().into_iter().chain(list_reports()).collect()
}

fn see_the_tasks() -> Person {
    Person::see(Tool::Optimize, list_everything())
}

fn compare_every_size(mut person: Person, name: &str) {
    for size in SIZES {
        compare(&mut person, name, size);
    }
}

fn review_both_tasks() -> Person {
    let mut person = see_the_tasks();
    person.go_to("dns-cache");
    person.type_key(' ');
    person.press(KeyCode::Enter);
    person
}

#[test]
fn a_list_of_tasks() {
    compare_every_size(see_the_tasks(), "tasks");
}

#[test]
fn a_list_of_tasks_while_checking() {
    let mut person = Person::open(Screen::Optimize);
    for item in [&list_reports()[0], &list_tasks()[0]] {
        let event = ScanEvent::Item(item.clone());
        person.app.update(Message::Scan(Tool::Optimize, event));
    }
    let awaited = "Some checks have not answered yet. Each of them has 10 seconds.";
    let waits = Message::ScanWaits(Tool::Optimize, awaited.into());
    person.app.update(waits);
    compare_every_size(person, "tasks_checking");
}

#[test]
fn the_details_of_a_report() {
    let mut person = see_the_tasks();
    person.go_to("failed-services");
    person.press(KeyCode::Right);
    compare_every_size(person, "task_details");
}

#[test]
fn the_review_says_what_changes_and_shows_the_command() {
    let mut person = review_both_tasks();
    person.resize(70, 24);
    let words: Vec<String> = person.look().split_whitespace().map(Into::into).collect();
    let page = words.join(" ");
    for text in [
        "Will be done",
        "Writes the files of ~/.local/share/mime again",
        "Runs: /usr/bin/update-mime-database",
        "Runs: sudo /usr/bin/resolvectl flush-caches",
        "although only useful when a site does not open",
    ] {
        assert!(page.contains(text), "{text}\n{}", person.look());
    }
    assert!(!page.contains("emove"), "{}", person.look());
    compare_every_size(person, "task_review");
}

#[test]
fn a_question_about_tasks() {
    let mut person = review_both_tasks();
    person.press(KeyCode::Enter);
    let page = person.look();
    assert!(
        page.contains("Do 2 tasks now?") && !page.contains("emove"),
        "{page}"
    );
    compare_every_size(person, "task_question");
}

#[test]
fn the_result_of_tasks() {
    let mut person = review_both_tasks();
    person.press(KeyCode::Enter);
    let effects = person.press(KeyCode::Enter);
    assert!(matches!(&effects[..], [Effect::Apply(approved)] if approved.tool == Tool::Optimize));
    for (id, outcome) in [
        ("file-types", Outcome::Removed),
        ("dns-cache", Outcome::Skipped("sudo refused".into())),
    ] {
        person
            .app
            .update(Message::Apply(ApplyEvent::Started(id.into())));
        let freed = Size::Exact(0);
        let ended = ApplyEvent::Finished {
            id: id.into(),
            outcome,
            freed,
        };
        person.app.update(Message::Apply(ended));
    }
    let report = Report {
        removed: 1,
        skipped: 1,
        free_space_gain: Some(4_096),
        ..Report::default()
    };
    person.app.update(Message::Applied(Ok(report)));
    let page = person.look();
    assert!(page.contains("Done: 1 task. Skipped: 1."), "{page}");
    assert!(!page.contains("emove") && !page.contains("space"), "{page}");
    compare_every_size(person, "task_result");
}

#[test]
fn reports_stand_last_without_a_box() {
    let mut person = see_the_tasks();
    let page = person.look();
    let find = |text: &str| page.find(text).unwrap_or_else(|| panic!("{text}\n{page}"));
    assert!(find("Forget stored") < find("Background services that failed"));
    let rows = page
        .lines()
        .filter(|line| line.contains("Background services"));
    assert!(
        rows.clone().count() > 0 && rows.clone().all(|row| !row.contains('[')),
        "{page}"
    );
    person.go_to("failed-services");
    person.type_key(' ');
    assert!(person.read_notice().contains("only you can decide"));
    assert_eq!(person.list_ticked(), ["file-types"]);
}

#[test]
fn everything_can_be_selected_but_reports_and_what_is_fine() {
    let mut person = see_the_tasks();
    person.type_key('a');
    assert_eq!(person.list_ticked(), ["file-types", "dns-cache"]);
    assert!(person.read_notice().contains("Selected 1 more task."));
    person.type_key('n');
    assert!(person.read_notice().contains("Unselected 2 tasks."));
    person.press(KeyCode::Enter);
    assert_eq!(person.app.stage, Stage::List);
    assert!(person.read_notice().contains("Space selects the task"));
}

#[test]
fn the_overview_total_does_not_change() {
    let mut person = Person::open(Screen::Overview);
    person.finish_every_scan();
    let before = person.look();
    person.open_page(Screen::Optimize);
    person.finish_scan(Tool::Optimize, list_everything());
    person.open_page(Screen::Overview);
    let after = person.look();
    let leave_out_the_menu = |page: &str| {
        let panels = page
            .lines()
            .map(|line| line.split_once('│').map_or(line, |(_, it)| it));
        panels.collect::<Vec<_>>().join("\n")
    };
    assert_eq!(leave_out_the_menu(&before), leave_out_the_menu(&after));
    assert!(
        person
            .app
            .overview
            .find_last_total(Tool::Optimize)
            .is_none()
    );
}

#[test]
fn the_checks_start_when_the_page_opens_and_not_before() {
    let mut person = Person::open(Screen::Clean);
    person.finish_scan(Tool::Clean, list_caches());
    let effects = person.open_page(Screen::Optimize);
    assert!(matches!(effects[..], [Effect::StartScan(Tool::Optimize)]));
    person.wait(Duration::from_secs(1));
    assert!(person.type_key('r').is_empty());
    person.finish_scan(Tool::Optimize, list_everything());
    let effects = person.type_key('r');
    assert!(matches!(effects[..], [Effect::StartScan(Tool::Optimize)]));
}
