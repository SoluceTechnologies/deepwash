use std::path::PathBuf;

use deepwash_core::model::{Item, Method, Risk, Size, Target, Tool};
use deepwash_core::rules::RuleBook;
use ratatui::crossterm::event::KeyCode;

use super::person::Person;
use super::plans::{build_folder, finish, leave_unticked, protect};
use super::recorded::compare;
use crate::run::RefusedChoice;
use crate::tui::message::{Effect, Message, Screen, Stage};

const SIZES: [(u16, u16); 4] = [(140, 40), (100, 30), (70, 24), (60, 16)];

fn build_cache(rule: &str, place: &str, size: Size, days: u32) -> Item {
    let rule = RuleBook::load().unwrap().find(rule).unwrap();
    let path = PathBuf::from(format!("/home/zoe/{place}"));
    let name = path.to_str().unwrap().to_string();
    let mut item = build_folder("", "", "", size, days);
    if let Target::Path { identity, .. } = &item.target {
        item.target = Target::Path {
            root: path.parent().unwrap().into(),
            path,
            identity: *identity,
            method: Method::Delete,
        };
    }
    let details = [("Rule", rule.id.as_str()), ("Family", rule.family.name())];
    Item {
        id: name.clone(),
        label: name,
        tool: Tool::Clean,
        group: rule.name.clone(),
        details: details
            .map(|(key, value)| (key.into(), value.into()))
            .into(),
        risk: rule.risk,
        preselected: rule.risk == Risk::Safe,
        ..item
    }
}

pub fn list_caches() -> Vec<Item> {
    let browsers = build_cache(
        "playwright-browsers",
        ".cache/ms-playwright",
        Size::Exact(1_100_000_000),
        60,
    );
    let caution = RuleBook::load().unwrap().find("playwright-browsers");
    let caution = caution.unwrap().caution.clone().unwrap();
    let chrome = |place: &str, megabytes: u64| {
        let size = Size::Exact(megabytes * 1_000_000);
        build_cache("chrome-cache", place, size, 0)
    };
    vec![
        build_cache("npm-cache", ".npm/_cacache", Size::Exact(2_300_000_000), 3),
        leave_unticked(browsers, Risk::Costly, &caution),
        build_cache(
            "pnpm-cache",
            ".cache/pnpm",
            Size::Estimated(410_000_000),
            12,
        ),
        chrome(".cache/google-chrome/Default/Cache", 620),
        chrome(".cache/google-chrome/Profile 1/Code Cache", 88),
        chrome(
            ".var/app/com.google.Chrome/config/google-chrome/Profile 1/DawnGraphiteCache",
            4,
        ),
        protect(
            build_cache("slack-cache", ".config/Slack/Cache", Size::Unknown, 0),
            "slack is running. Close it, then try again",
        ),
    ]
}

fn compare_every_size(mut person: Person, name: &str) {
    for size in SIZES {
        compare(&mut person, name, size);
    }
}

#[test]
fn a_complete_list_of_caches() {
    compare_every_size(Person::see(Tool::Clean, list_caches()), "caches");
}

#[test]
fn the_details_of_a_cache() {
    let mut person = Person::see(Tool::Clean, list_caches());
    person.go_to("ms-playwright");
    person.press(KeyCode::Right);
    compare_every_size(person, "cache_details");
}

#[test]
fn a_review_of_caches() {
    let mut person = Person::see(Tool::Clean, list_caches());
    person.go_to("ms-playwright");
    person.type_key(' ');
    person.press(KeyCode::Enter);
    compare_every_size(person, "cache_review");
}

#[test]
fn a_cache_is_named_by_its_application_and_its_short_path() {
    let person = Person::see(Tool::Clean, list_caches());
    let screen = person.look();
    for expected in ["npm cache", "~/.npm/_cacache", "slow to rebuild"] {
        assert!(screen.contains(expected), "{expected}\n{screen}");
    }
    assert!(!screen.contains("/home/zoe/.npm/_cacache  "), "{screen}");
}

#[test]
fn the_details_end_with_the_identifier_and_the_source_of_the_rule() {
    let mut person = Person::see(Tool::Clean, list_caches());
    person.go_to(".npm");
    person.press(KeyCode::Right);
    let screen = person.look();
    let place = |text: &str| {
        screen
            .find(text)
            .unwrap_or_else(|| panic!("{text}\n{screen}"))
    };
    let facts = place("Rule: npm-cache; Family: Developer tools");
    let identifier = place(" /home/zoe/.npm/_cacache");
    assert!(facts < identifier && identifier < place("Sources:"));
}

#[test]
fn a_refused_cache_is_named_once_and_shortly() {
    let mut person = Person::see(Tool::Clean, list_caches());
    person.go_to("Slack");
    person.type_key(' ');
    let notice = person.read_notice();
    let expected = "~/.config/Slack/Cache cannot be selected: slack is running";
    assert!(notice.starts_with(expected), "{notice}");

    let mut person = Person::open(Screen::Clean);
    let mut scanned = finish(list_caches(), Vec::new());
    scanned.findings.refused_choices = vec![RefusedChoice {
        id: "/home/zoe/.config/Slack/Cache".into(),
        reason: "slack is running. Close it, then try again".into(),
    }];
    let done = Message::ScanDone(Tool::Clean, Ok(scanned));
    person.app.update(done);
    person.resize(140, 40);
    let screen = person.look();
    let expected = "'~/.config/Slack/Cache' is not selected: slack is running";
    assert!(screen.contains(expected), "{screen}");
}

#[test]
fn caches_are_filtered_by_application_and_by_path() {
    for (typed, expected) in [
        ("google", 3),
        ("~/.npm", 1),
        (".cache/ms", 1),
        ("npm cache", 2),
        ("nothing like this", 0),
    ] {
        let mut person = Person::see(Tool::Clean, list_caches());
        person.type_key('/');
        for letter in typed.chars() {
            person.press_now(KeyCode::Char(letter));
        }
        let shown = person.list().view.iterate_positions().count();
        assert_eq!(shown, expected, "{typed}");
    }
}

#[test]
fn a_cache_enters_the_keep_list_and_is_not_regrouped() {
    let mut person = Person::see(Tool::Clean, list_caches());
    person.type_key('g');
    assert!(person.read_notice().contains("by application"));
    person.go_to(".npm");
    let effects = person.type_key('K');
    let [Effect::Keep(path)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert!(path.ends_with(".npm/_cacache"));
    assert!(!person.list_ticked().iter().any(|id| id.contains(".npm")));
}

#[test]
fn what_is_approved_belongs_to_clean() {
    let mut person = Person::see(Tool::Clean, list_caches());
    person.press(KeyCode::Enter);
    person.press(KeyCode::Enter);
    let effects = person.press(KeyCode::Enter);
    let [Effect::Apply(approved)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(approved.tool, Tool::Clean);
    assert_eq!(person.app.stage, Stage::Progress);
}

#[test]
fn a_low_overview_says_what_it_leaves_out() {
    let mut person = Person::open(Screen::Overview);
    person.finish_every_scan_with_a_warning();
    compare(&mut person, "overview_low_first", (60, 16));
    person.press(KeyCode::End);
    compare(&mut person, "overview_low_last", (60, 16));
}

#[test]
fn the_pointed_tool_stays_in_sight_on_a_low_page() {
    for scans in [false, true] {
        let mut person = Person::open(Screen::Overview);
        if scans {
            person.finish_every_scan_with_a_warning();
        } else {
            person.fail_every_scan();
        }
        person.resize(60, 16);
        for name in ["Clean", "Docker", "Purge"] {
            let screen = person.look();
            let lines: Vec<&str> = screen.lines().collect();
            let title = format!("› {name}");
            let place = lines.iter().position(|line| line.starts_with(&title));
            let place = place.unwrap_or_else(|| panic!("{title}\n{screen}"));
            let end = lines
                .iter()
                .rposition(|line| line.contains("────"))
                .unwrap();
            assert!(place + 3 <= end, "{screen}");
            assert!(screen.contains("Free space on the disk"), "{screen}");
            let is_shown = |tool: &&str| {
                let mut lines = lines.iter().skip(3);
                lines.any(|line| line.trim_start_matches(['›', ' ']).starts_with(*tool))
            };
            let tools = ["Clean", "Docker", "Purge"];
            let above = tools.iter().take_while(|tool| !is_shown(tool)).count();
            assert_eq!(screen.contains("more above"), above > 0, "{screen}");
            let says = screen.contains(&format!(" {above} more above "));
            assert!(above == 0 || says, "{screen}");
            person.press(KeyCode::Down);
        }
    }
}
