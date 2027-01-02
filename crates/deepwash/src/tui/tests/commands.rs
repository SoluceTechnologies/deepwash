use std::path::PathBuf;
use std::time::Duration;

use deepwash_core::exec::ApplyEvent;
use deepwash_core::model::{Item, OwnerCommand, Risk, Size, Target, Tool};
use deepwash_core::rules::RuleBook;
use ratatui::crossterm::event::KeyCode;

use super::caches::list_caches;
use super::person::Person;
use super::plans::leave_unticked;
use super::recorded::compare;
use crate::tui::message::{Effect, Message};

const SIZES: [(u16, u16); 4] = [(140, 40), (100, 30), (70, 24), (60, 16)];
const APT: &str = "sudo -H /usr/bin/apt-get -o Dir::Cache::Archives=/var/cache/apt/archives clean";
const PNPM: &str =
    "/home/zoe/.local/bin/pnpm --config.store-dir=/home/zoe/.local/share/pnpm/store store prune";

fn build_command(command: OwnerCommand, line: &str, place: &str, details: &[(&str, &str)]) -> Item {
    let rule = RuleBook::load().unwrap().find(command.name()).unwrap();
    let cache = list_caches().remove(0);
    let shared = [("Rule", rule.id.as_str()), ("Family", rule.family.name())];
    let details = shared.iter().chain(details);
    Item {
        id: format!("owner:{}", command.name()),
        group: rule.name.clone(),
        label: line.into(),
        details: details
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect(),
        target: Target::Owner {
            command,
            command_line: line.split(' ').map(str::to_string).collect(),
            passed_on: Vec::new(),
            extra: Vec::new(),
            place: Some(PathBuf::from(place)),
            also_changes: Vec::new(),
            shown: None,
        },
        risk: rule.risk,
        last_used: None,
        ..cache
    }
}

fn list_commands() -> Vec<Item> {
    let archives = "/var/cache/apt/archives";
    let mut apt = build_command(
        OwnerCommand::AptClean,
        APT,
        archives,
        &[("Folder", archives), ("Rights", "administrator")],
    );
    apt.size = Size::AtLeast(730_000_000);
    let apt = leave_unticked(apt, Risk::Safe, "it needs the rights of the administrator");
    let store = "/home/zoe/.local/share/pnpm/store";
    let mut pnpm = build_command(
        OwnerCommand::PnpmStorePrune,
        PNPM,
        store,
        &[
            ("Folder", store),
            ("The folder holds", "1.2 GB"),
            ("May also change", "/home/zoe/.cache/pnpm"),
        ],
    );
    pnpm.size = Size::Unknown;
    let reason = "pnpm decides what goes, and Deepwash cannot list it before";
    let pnpm = leave_unticked(pnpm, Risk::Costly, reason);
    vec![list_caches().remove(0), pnpm, apt]
}

fn compare_every_size(mut person: Person, name: &str) {
    for size in SIZES {
        compare(&mut person, name, size);
    }
}

fn see_the_commands_ticked() -> Person {
    let mut person = Person::see(Tool::Clean, list_commands());
    for name in ["apt-clean", "pnpm-store-prune"] {
        person.go_to(name);
        person.type_key(' ');
    }
    person
}

#[test]
fn a_list_with_commands() {
    compare_every_size(Person::see(Tool::Clean, list_commands()), "commands");
}

#[test]
fn the_details_of_a_command() {
    let mut person = Person::see(Tool::Clean, list_commands());
    person.go_to("apt-clean");
    person.press(KeyCode::Right);
    compare_every_size(person, "command_details");
}

#[test]
fn a_review_of_commands() {
    let mut person = see_the_commands_ticked();
    person.press(KeyCode::Enter);
    compare_every_size(person, "command_review");
}

#[test]
fn a_question_about_commands() {
    let mut person = see_the_commands_ticked();
    person.press(KeyCode::Enter);
    let read = |person: &Person| -> String {
        let screen = person.look();
        let panel = screen.lines().filter_map(|line| line.split('│').nth(1));
        let words: Vec<&str> = panel.flat_map(str::split_whitespace).collect();
        words.join(" ")
    };
    let review = read(&person);
    assert!(review.contains(APT), "{review}");
    assert!(review.contains("after sudo asks for your password: 1"));
    person.wait(Duration::from_secs(2));
    person.press(KeyCode::Enter);
    let question = read(&person);
    assert!(
        question.contains("Permanently remove 3 items"),
        "{question}"
    );
    assert!(!question.contains("apt-get"), "{question}");
    compare_every_size(person, "command_question");
}

#[test]
fn keeping_a_command_keeps_the_folder_that_it_empties() {
    let mut person = Person::see(Tool::Clean, list_commands());
    person.go_to("apt-clean");
    let effects = person.type_key('K');
    let [Effect::Keep(path)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(path.to_str(), Some("/var/cache/apt/archives"));
}

#[test]
fn a_command_that_lasts_is_named_while_it_runs() {
    let mut person = see_the_commands_ticked();
    person.press(KeyCode::Enter);
    person.wait(Duration::from_secs(2));
    person.press(KeyCode::Enter);
    person.wait(Duration::from_secs(2));
    person.press(KeyCode::Enter);
    let started = ApplyEvent::Started("owner:pnpm-store-prune".into());
    person.app.update(Message::Apply(started));
    person.wait(Duration::from_secs(3));
    let screen = person.look();
    assert!(screen.contains("Still at work, and never cut:"), "{screen}");
    assert!(!screen.contains("engine"), "{screen}");
}
