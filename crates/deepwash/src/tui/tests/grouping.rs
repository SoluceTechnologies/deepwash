use deepwash_core::model::{DockerKind, Item, Size, Tool};
use ratatui::crossterm::event::KeyCode;

use super::objects::{build_engine, build_object, list_objects};
use super::person::Person;
use super::plans::finish;
use crate::tui::message::{Message, Screen};

fn build_container(name: &str, project: Option<&str>) -> Item {
    let mut item = build_object(DockerKind::Container, name, Size::Exact(5));
    let project = project.map(|project| ("Compose project".into(), project.into()));
    item.details.extend(project);
    item
}

pub fn list_containers_of_projects() -> Vec<Item> {
    let mut items = vec![
        build_container("shop-api-1", Some("shop")),
        build_container("lonely", None),
        build_container("blog-web-1", Some("blog")),
        build_container("shop-web-1", Some("shop")),
    ];
    let others = list_objects().into_iter();
    items.extend(others.filter(|item| !item.id.starts_with("container")));
    items
}

fn list_titles(person: &Person) -> Vec<String> {
    let screen = person.look();
    let lines = screen.lines().map(|line| line.chars().skip(25).collect());
    let titles = lines.filter(|line: &String| {
        ["Compose project '", "Containers", "Images", "Build cache"]
            .iter()
            .any(|title| line.starts_with(&format!(" {title}")))
    });
    let titles = titles.map(|line| line.trim().to_string());
    titles.filter(|title| !title.ends_with('.')).collect()
}

#[test]
fn g_groups_docker_items_by_compose_project() {
    let mut person = Person::see(Tool::Docker, list_containers_of_projects());
    let by_kind = list_titles(&person);
    assert_eq!(by_kind, ["Containers", "Images", "Build cache"]);
    person.go_to("blog-web-1");
    person.type_key(' ');
    let ticked: Vec<String> = person.list_ticked().into_iter().map(Into::into).collect();
    person.type_key('g');
    assert_eq!(
        list_titles(&person),
        [
            "Compose project 'blog'",
            "Compose project 'shop'",
            "Containers without a Compose project",
            "Images",
            "Build cache"
        ]
    );
    assert_eq!(person.list_ticked(), ticked);
    assert!(person.name_item_at_cursor().contains("blog-web-1"));
    person.type_key('g');
    assert_eq!(list_titles(&person), by_kind);
    assert_eq!(person.list_ticked(), ticked);
    assert!(person.name_item_at_cursor().contains("blog-web-1"));
}

#[test]
fn the_grouping_stays_with_a_filter_and_over_a_new_scan() {
    let mut person = Person::see(Tool::Docker, list_containers_of_projects());
    person.type_key('g');
    person.type_key('/');
    for letter in "shop".chars() {
        person.type_key(letter);
    }
    person.press(KeyCode::Enter);
    let titles = list_titles(&person);
    assert_eq!(titles, ["Compose project 'shop'", "Images"]);
    person.type_key('r');
    person.finish_scan(Tool::Docker, list_containers_of_projects());
    assert_eq!(list_titles(&person), titles);
}

#[test]
fn g_after_another_order_groups_by_project() {
    let mut person = Person::see(Tool::Docker, list_containers_of_projects());
    person.type_key('s');
    person.type_key('g');
    assert_eq!(list_titles(&person)[0], "Compose project 'blog'");
}

#[test]
fn a_project_of_the_same_name_in_two_engines_makes_two_groups() {
    let mut other = build_container("shop-web-1", Some("shop"));
    let mut engine = build_engine(true);
    engine.name = "colima".into();
    engine.address = "unix:///another.sock".into();
    if let deepwash_core::model::Target::Docker { engine: at, .. } = &mut other.target {
        at.clone_from(&engine.address);
    }
    other.id = "container:shop-web-1@colima".into();
    let items = vec![build_container("shop-web-1", Some("shop")), other];
    let mut person = Person::open(Screen::Docker);
    let scanned = finish(items, vec![build_engine(true), engine]);
    person
        .app
        .update(Message::ScanDone(Tool::Docker, Ok(scanned)));
    person.type_key('g');
    let mut titles = list_titles(&person);
    titles.sort();
    assert_eq!(
        titles,
        [
            "Compose project 'shop' (colima)",
            "Compose project 'shop' (default)"
        ]
    );
}

#[test]
fn the_name_of_a_project_never_acts_on_the_terminal() {
    let items = vec![build_container("web", Some("\u{1b}[2J\u{202e}\nforged"))];
    let mut person = Person::see(Tool::Docker, items);
    person.type_key('g');
    let screen = person.look();
    assert!(
        screen.contains("Compose project '\u{fffd}[2J\u{fffd}"),
        "{screen}"
    );
    assert!(!screen.contains(['\u{1b}', '\u{202e}']), "{screen}");
}

#[test]
fn folders_say_that_they_are_grouped_already() {
    let mut person = Person::see_folders();
    let before = person.list().view.rows.clone();
    person.type_key('g');
    assert_eq!(person.list().view.rows, before);
    assert!(person.read_notice().contains("already"));
}
