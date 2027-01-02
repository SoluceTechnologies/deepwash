use std::path::PathBuf;

use deepwash_core::model::{
    Item, OwnerCommand, Risk, Size, State, Target, Tool, Weight, WhyNotTicked,
};
use deepwash_core::providers::{ANSWER, CHANGES, COMMAND, FOUND, SHOWS_MORE, SOURCE, WHY};
use ratatui::crossterm::event::KeyCode;

use super::person::Person;

const PAGE_OF_THE_FILE_TYPES: &str =
    "https://manpages.debian.org/unstable/shared-mime-info/update-mime-database.1.en.html";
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
    let page = match told.id {
        "file-types" => PAGE_OF_THE_FILE_TYPES,
        _ => "https://docs.example/page",
    };
    let source = (SOURCE, page);
    let command = target
        .find_command_line()
        .map(|words| (COMMAND, words.join(" ")));
    let command = command.iter().map(|(name, value)| (*name, value.as_str()));
    let details = shared
        .iter()
        .chain(more)
        .copied()
        .chain(command)
        .chain([source]);
    Item {
        id: told.id.into(),
        tool: Tool::Optimize,
        group: group.into(),
        label: told.name.into(),
        details: details
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect(),
        reasons_not_ticked: Vec::new(),
        target,
        size: Size::Exact(0),
        risk: Risk::Safe,
        preselected: false,
        state: State::Available,
        last_used: None,
        blocked_by: Vec::new(),
        stops_first: Vec::new(),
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

pub fn list_tasks() -> Vec<Item> {
    let group = "Deepwash can do this";
    let types = Told {
        id: "file-types",
        name: "Renew the list of file types",
        need: "needed",
        answer: "File types were added after the list was written",
        why: "When a file type is added, programs do not know it before this list is written again",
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
    let line = "sudo /usr/bin/killall -HUP mDNSResponder";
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

pub fn list_reports() -> Vec<Item> {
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

pub fn list_everything() -> Vec<Item> {
    list_tasks().into_iter().chain(list_reports()).collect()
}

pub fn see_the_tasks() -> Person {
    Person::see(Tool::Optimize, list_everything())
}

pub fn review_both_tasks() -> Person {
    let mut person = see_the_tasks();
    person.go_to("dns-cache");
    person.type_key(' ');
    person.press(KeyCode::Enter);
    person
}
