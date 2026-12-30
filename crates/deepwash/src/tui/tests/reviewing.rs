use deepwash_core::model::{DockerKind, Item, Risk, Size, Tool};
use ratatui::crossterm::event::KeyCode;

use super::objects::{build_object, list_objects};
use super::person::Person;
use super::plans::{build_folder, leave_unticked, list_folders};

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
            "41 days",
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
        assert!(review.contains("40days"), "{width}\n{review}");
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
        screen.contains("1 container, 1 image, 1 build cache row"),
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
        assert!(notice.contains("Ticked 3 more items"), "{notice}");
        assert!(notice.contains("left 3 of them unticked for a reason"));
        person.press(KeyCode::Enter);
        let page = person.look();
        let reasons = page.lines().filter(|line| line.contains("although "));
        assert_eq!(reasons.count(), 3, "{width}\n{page}");
        assert!(page.contains("although it changed less than 7 days ago"));
        assert!(page.contains("although it holds 'a-package-with"), "{page}");
    }
    let mut person = Person::see_folders();
    person.press(KeyCode::Enter);
    assert!(!person.look().contains("although "));
}
