use deepwash_core::model::{DockerKind, Item, Risk, Size, Tool, Weight, WhyNotTicked};
use ratatui::crossterm::event::KeyCode;

use super::objects::{build_object, list_objects};
use super::person::Person;
use super::plans::{build_folder, leave_unticked, list_folders};
use super::recorded::compare;

const WIDTHS: [u16; 5] = [60, 70, 89, 100, 140];

fn read_whole_page(person: &mut Person) -> String {
    let mut lines: Vec<String> = Vec::new();
    person.press(KeyCode::Home);
    loop {
        let screen = person.look();
        let has_more = screen.contains("more below");
        for line in screen.lines() {
            let line = line.rsplit('│').next().unwrap_or(line).trim();
            lines.push(line.to_string());
        }
        if !has_more {
            return lines.join(" ");
        }
        person.press(KeyCode::Down);
    }
}

fn join_words(text: &str) -> String {
    text.split_whitespace().collect()
}

#[test]
fn the_review_shows_the_project_and_the_age_of_a_stopped_container() {
    for width in WIDTHS {
        let mut person = Person::see(Tool::Docker, list_objects());
        person.resize(width, 24);
        person.press(KeyCode::Enter);
        let page = read_whole_page(&mut person);
        for expected in [
            "Compose project: shop",
            "41 days ago",
            "Stopped: 2026-12-01 10:20 UTC",
        ] {
            assert!(
                join_words(&page).contains(&join_words(expected)),
                "{width} {expected}\n{page}"
            );
        }
    }
}

fn build_image_with_many_names() -> (Item, Vec<String>) {
    let tags: Vec<String> = (1..9)
        .map(|number| format!("registry.example.net/team/app:{number}"))
        .collect();
    let digests: Vec<String> = (1..9)
        .map(|number| format!("mirror{number}:5000/app@sha256:{number}"))
        .collect();
    let mut image = build_object(DockerKind::Image, &tags.join(", "), Size::Estimated(1_000));
    image.id = "image:sha256:1@default".into();
    image
        .details
        .push(("Repository and digest".into(), digests.join(", ")));
    (
        leave_unticked(image, Risk::Data, "it has a name"),
        [tags, digests].concat(),
    )
}

#[test]
fn every_name_of_an_image_can_be_read_in_the_details_and_in_the_review() {
    let (image, names) = build_image_with_many_names();
    for width in WIDTHS {
        let mut person = Person::see(Tool::Docker, vec![image.clone()]);
        person.resize(width, 24);
        person.press(KeyCode::Right);
        let details = join_words(&read_whole_page(&mut person));
        person.press(KeyCode::Esc);
        person.type_key(' ');
        person.press(KeyCode::Enter);
        let review = join_words(&read_whole_page(&mut person));
        for name in &names {
            assert!(details.contains(name), "{width} {name}\n{details}");
            assert!(review.contains(name), "{width} {name}\n{review}");
        }
    }
}

#[test]
fn the_review_shows_the_whole_path_of_a_folder() {
    let project = format!("clients/{}/app", "long-name-".repeat(12));
    let name = format!("packages/{}/node_modules", "deep-".repeat(20));
    let folder = build_folder(&project, &name, "npm packages", Size::Exact(9), 40);
    for width in WIDTHS {
        let mut person = Person::see(Tool::Purge, vec![folder.clone()]);
        person.resize(width, 24);
        person.press(KeyCode::Enter);
        let review = join_words(&read_whole_page(&mut person));
        assert!(review.contains(&project), "{width}\n{review}");
        assert!(review.contains(&name), "{width}\n{review}");
        assert!(review.contains("40daysago"), "{width}\n{review}");
    }
}

#[test]
fn a_question_about_one_engine_names_it_once() {
    let mut person = Person::see_objects();
    person.press(KeyCode::Enter);
    person.press(KeyCode::Enter);
    let screen = person.look();
    assert_eq!(
        screen.matches("Docker engine 'default'").count(),
        1,
        "{screen}"
    );
    assert!(
        screen.contains("Permanently remove 3 items (~1.8 GB)?"),
        "{screen}"
    );
}

#[test]
fn the_review_says_why_the_scan_had_left_an_item_unticked() {
    let long = "it holds 'a-package-with-a-long-name', which the install record does not name, so installing again may not bring it back";
    let mut folders = list_folders();
    folders.push(leave_unticked(
        build_folder("long", "node_modules", "npm packages", Size::Exact(1), 41),
        Risk::Safe,
        long,
    ));
    for width in WIDTHS {
        let mut person = Person::see(Tool::Purge, folders.clone());
        person.resize(width, 40);
        person.type_key('a');
        let notice = person.read_notice();
        assert!(notice.contains("Selected 3 more items"), "{notice}");
        assert!(notice.contains("3 of them were not selected by default"));
        person.press(KeyCode::Enter);
        let page = person.look();
        assert_eq!(page.matches("although ").count(), 3, "{width}\n{page}");
        let page = join_words(&read_whole_page(&mut person));
        for reason in [long, "it changed less than 7 days ago"] {
            assert!(page.contains(&join_words(&format!("although {reason}"))));
        }
    }
    let mut person = Person::see_folders();
    person.press(KeyCode::Enter);
    assert!(!person.look().contains("although "));
}

fn describe_environment(risk: Risk, reasons: &[(&str, Weight)]) -> Item {
    let mut item = build_folder("lab", ".venv", "Python environment", Size::Exact(1), 41);
    item.risk = risk;
    item.preselected = false;
    let reasons = reasons.iter();
    item.reasons_not_ticked = reasons
        .map(|(reason, weight)| WhyNotTicked::new(*reason, *weight))
        .collect();
    item
}

const RECENT: &str = "it changed in the last 7 days";
const NO_LOCK_FILE: &str = "no lock file is beside it and no install record above names it, so other versions may come back";
const HANDMADE: &str = "it holds 'src', which the tools for Python environments do not make, so it may exist nowhere else";

#[test]
fn every_reason_of_data_is_written_in_full_and_the_serious_one_first() {
    let weights = [
        (RECENT, Weight::Passing),
        (NO_LOCK_FILE, Weight::Lasting),
        (HANDMADE, Weight::OnlyCopy),
    ];
    for width in WIDTHS {
        let item = describe_environment(Risk::Data, &weights);
        let mut person = Person::see(Tool::Purge, vec![item]);
        person.resize(width, 24);
        person.type_key(' ');
        person.press(KeyCode::Enter);
        let page = join_words(&read_whole_page(&mut person));
        let find = |reason: &str| page.find(&join_words(&format!("although {reason}")));
        let places = [HANDMADE, NO_LOCK_FILE, RECENT].map(find);
        assert!(places.iter().all(Option::is_some), "{width} {page}");
        assert!(places.is_sorted(), "{width} {page}");
    }
}

#[test]
fn another_item_shows_its_weightiest_reason_whole_and_counts_the_others() {
    let weights = [(RECENT, Weight::Passing), (NO_LOCK_FILE, Weight::Lasting)];
    for width in WIDTHS {
        let item = describe_environment(Risk::Costly, &weights);
        let mut person = Person::see(Tool::Purge, vec![item]);
        person.resize(width, 24);
        person.type_key(' ');
        person.press(KeyCode::Enter);
        let page = join_words(&read_whole_page(&mut person));
        let expected = join_words(&format!("although {NO_LOCK_FILE} (1 more)"));
        assert!(page.contains(&expected), "{width} {page}");
        assert_eq!(page.matches("although").count(), 1);
    }
}

#[test]
fn the_review_counts_at_its_head_what_the_scan_had_left() {
    let sentence = "3 of these items were not selected by default.";
    let mut folders = list_folders();
    for number in 0..20 {
        let project = format!("project-{number}");
        folders.push(build_folder(&project, "target", "x", Size::Exact(1), 41));
    }
    let mut person = Person::see(Tool::Purge, folders.clone());
    person.resize(60, 16);
    person.type_key('a');
    person.go_to(".terragrunt-cache");
    person.type_key(' ');
    person.press(KeyCode::Enter);
    assert!(person.look().contains(sentence), "{}", person.look());
    let mut untouched = Person::see(Tool::Purge, folders);
    for _ in 0..2 {
        untouched.press(KeyCode::Enter);
        assert!(!untouched.look().contains("by default"));
    }
}

fn describe_application() -> Item {
    let mut item = build_folder(
        "draw",
        "Draw",
        "application",
        Size::Estimated(9_000_000),
        41,
    );
    item.tool = Tool::Uninstall;
    item.label = "Draw".into();
    item.risk = Risk::Costly;
    item.details = UNINSTALL_FACTS
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .into();
    item
}

const UNINSTALL_FACTS: [(&str, &str); 6] = [
    ("Package", "draw"),
    (
        "What goes",
        "draw 1.0, draw-data 1.0, draw-plugins 1.0, desktop-helper 2.0",
    ),
    ("Starts", "sudo /usr/bin/apt-get remove draw:native"),
    ("Window", "its own uninstaller opens, and asks there"),
    ("May go too", "what a plugin adds"),
    ("What stays", "its settings in /etc"),
];

#[test]
fn the_review_shows_every_fact_of_an_application() {
    for width in WIDTHS {
        let mut person = Person::see(Tool::Purge, vec![describe_application()]);
        person.resize(width, 24);
        person.press(KeyCode::Enter);
        let page = join_words(&read_whole_page(&mut person));
        for (key, value) in UNINSTALL_FACTS {
            let fact = join_words(&format!("{key}: {value}"));
            assert!(page.contains(&fact), "{width} {key}\n{page}");
        }
    }
}

#[test]
fn the_page_of_an_application_with_four_packages_looks_as_recorded() {
    let mut person = Person::see(Tool::Purge, vec![describe_application()]);
    person.press(KeyCode::Enter);
    compare(&mut person, "review_of_an_application", (100, 30));
}

#[test]
fn the_last_question_keeps_the_count_the_size_and_what_exists_nowhere_else() {
    let mut person = Person::see_objects();
    person.go_to("volume:shop_data");
    person.type_key(' ');
    person.press(KeyCode::Enter);
    person.press(KeyCode::Enter);
    let page = person.look();
    for expected in [
        "Docker engine 'default'",
        "! 1 item may hold something that exists nowhere else.",
        "! Volumes, which hold data that may exist nowhere else: 1",
        "! Own files of the selected containers, lost for good: 2.1 MB",
        "Permanently remove 4 items (~2.3 GB)?",
    ] {
        assert!(page.contains(expected), "{expected}\n{page}");
    }
    for left in ["by default", "1 container", "Not available"] {
        assert!(!page.contains(left), "{left}\n{page}");
    }
}
