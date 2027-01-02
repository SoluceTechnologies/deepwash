use std::path::{Path, PathBuf};

use super::live_terminal::{LiveTerminal, Settings};
use crate::saved_nowhere::{
    OutsideAnyRepository, create_environment_with_work_inside, create_project_with_a_clone,
};
use crate::support::{MadeUpHome, is_there};

fn assert_needs_its_own_tick_and_y(
    home: &MadeUpHome,
    [root, sandbox, folder]: [&Path; 3],
    shown_in_the_review: &[&str],
) {
    let [root, sandbox] = [root, sandbox].map(|path| path.to_str().unwrap());
    let settings = Settings {
        variables: &[("DEEPWASH_SANDBOX", sandbox), ("ROOT", root)],
        ..Settings::default()
    };
    let command = "\"$DEEPWASH\" purge \"$ROOT\"";
    let Some(mut terminal) = LiveTerminal::open_with(home, command, &settings) else {
        return;
    };
    terminal.wait_for("0 items selected");
    terminal.type_text("a");
    terminal.wait_for("1 may hold data that exists nowhere else");
    terminal.wait_for("0 items selected");
    terminal.type_text(" ");
    terminal.read_then_type("1 item selected", "\r");
    terminal.wait_for("1 item may hold something that exists nowhere else");
    terminal.wait_for("Will be removed permanently");
    for sentence in shown_in_the_review {
        terminal.wait_for(sentence);
    }
    terminal.wait_for("1 of these items was not selected by default.");
    terminal.read_then_type("Will be removed permanently", "\r");
    terminal.wait_for("1 of these items was not selected by default.");
    terminal.read_then_type("Press y to remove", "\r");
    terminal.wait_for("Enter does not count here");
    assert!(is_there(folder));
    terminal.read_then_type("Press y to remove", "y");
    terminal.wait_for("Removed 1 item");
    assert!(!is_there(folder));
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 0);
}

#[test]
fn a_folder_that_git_does_not_vouch_for_needs_its_own_tick_and_y() {
    let (home, project) = (MadeUpHome::new(), OutsideAnyRepository::new());
    let places = [&project.root, &project.root, &project.dist].map(PathBuf::as_path);
    assert_needs_its_own_tick_and_y(&home, places, &["nowhere else"]);
}

#[test]
fn output_that_holds_a_repository_needs_its_own_tick_and_y() {
    let home = MadeUpHome::new();
    let target = create_project_with_a_clone(&home);
    let projects = home.locate(&["Projects"]);
    let places = [&projects, &home.sandbox, &target].map(PathBuf::as_path);
    assert_needs_its_own_tick_and_y(&home, places, &["saved elsewhere"]);
}

#[test]
fn work_inside_an_environment_is_named_in_the_review() {
    let home = MadeUpHome::new();
    let environment = create_environment_with_work_inside(&home);
    let projects = home.locate(&["Projects"]);
    let places = [&projects, &home.sandbox, &environment].map(PathBuf::as_path);
    assert_needs_its_own_tick_and_y(&home, places, &["it holds 'src'", "no lock file"]);
}
