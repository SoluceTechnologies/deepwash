use std::path::{Path, PathBuf};

use super::cleaning::Cleaning;
use crate::journal::Outcome;

const COMMAND: &str = "owner:uv-cache-clean";

struct Waiting {
    cleaning: Cleaning,
    folder: PathBuf,
}

fn prepare(script: &str) -> Waiting {
    let mut cleaning = Cleaning::new();
    cleaning.add_uv(script);
    let folder = cleaning.system.in_home(".config/made-up-settings");
    add(&mut cleaning, &folder, COMMAND);
    Waiting { cleaning, folder }
}

fn add(cleaning: &mut Cleaning, folder: &Path, blocker: &str) {
    cleaning.system.fill(folder, 10);
    cleaning.add_cache(folder);
    let item = cleaning.workshop.plan.items.last_mut().unwrap();
    item.blocked_by = vec![blocker.into()];
}

fn write(path: &Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn a_folder_that_waits_for_a_command_goes_after_it() {
    let mut waiting = prepare("echo uv >> order");
    let second = waiting.cleaning.system.in_home(".config/second");
    add(&mut waiting.cleaning, &second, write(&waiting.folder));
    let other = waiting.cleaning.system.in_home(".cache/other");
    waiting.cleaning.system.fill(&other, 10);
    waiting.cleaning.add_cache(&other);
    let applied = waiting.cleaning.workshop.apply_everything();
    assert_eq!(
        applied.list_started(),
        [
            write(&other),
            COMMAND,
            write(&waiting.folder),
            write(&second)
        ]
    );
    assert_eq!(applied.report.removed, 4, "{:?}", applied.outcomes);
}

#[test]
fn leftovers_wait_until_the_application_is_gone() {
    let waiting = prepare("echo closed by the person >&2; exit 1");
    let applied = waiting.cleaning.workshop.apply_everything();
    assert!(matches!(applied.outcome(COMMAND), Outcome::Failed(_)));
    let why = applied.explain_skip(write(&waiting.folder));
    assert!(why.contains("must go first"), "{why}");
    assert!(waiting.folder.exists());
}

#[test]
fn a_folder_inside_one_of_the_other_round_goes_with_it() {
    let mut waiting = prepare("echo uv >> order");
    let inside = waiting.folder.join("inside");
    waiting.cleaning.system.fill(&inside, 10);
    waiting.cleaning.add_cache(&inside);
    let applied = waiting.cleaning.workshop.apply_everything();
    assert!(
        applied
            .explain_skip(write(&inside))
            .contains("it is inside")
    );
    assert_eq!(*applied.outcome(write(&waiting.folder)), Outcome::Removed);
    assert!(!waiting.folder.exists());
}

#[test]
fn folders_that_wait_for_each_other_and_a_command_end_the_run() {
    let mut waiting = prepare("echo uv >> order");
    let second = waiting.cleaning.system.in_home(".config/second");
    add(&mut waiting.cleaning, &second, write(&waiting.folder));
    let blocker = write(&second).to_string();
    waiting.cleaning.workshop.plan.items[1]
        .blocked_by
        .push(blocker);
    let applied = waiting.cleaning.workshop.apply_everything();
    assert_eq!(applied.report.removed, 1);
    assert!(waiting.folder.exists() && second.exists());
}
