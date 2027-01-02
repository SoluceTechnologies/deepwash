use std::fs;
use std::path::{Path, PathBuf};

use super::fixtures::{Applied, Workshop};
use crate::exec::Trash;
use crate::model::{Selection, Tool};
use crate::providers::analyze::plan_removal;
use crate::providers::analyze::tests::fixtures::{guard_of, mark_in};

fn see_films() -> (Workshop, [PathBuf; 2]) {
    let workshop = Workshop::new();
    let films = ["videos/2019/a.mkv", "videos/2020/b.mkv"];
    let films = films.map(|film| workshop.home.create_large_file(film));
    (workshop, films)
}

pub fn choose(workshop: &mut Workshop, places: &[&str]) {
    let marked = places.iter().map(|place| mark_in(&workshop.home, place));
    let marked: Vec<_> = marked.collect();
    workshop.guard_tool_with(Tool::Analyze, guard_of(&marked));
    let plan = plan_removal(&workshop.home.dirs.home, &marked);
    for (mut item, place) in plan.items.into_iter().zip(places) {
        item.id = (*place).into();
        workshop.add_item(item);
    }
}

pub fn send(workshop: &Workshop) -> Applied {
    send_after(workshop, |_| {})
}

fn send_after(workshop: &Workshop, change: impl FnOnce(&Workshop)) -> Applied {
    let ids = workshop.plan.items.iter().map(|item| item.id.clone());
    let ids: Vec<String> = ids.collect();
    let mut selection = Selection::preselected(&workshop.plan);
    let refused = selection.tick_what_may_go(&workshop.plan, &ids);
    assert!(refused.is_empty(), "{refused:?}");
    workshop.apply_selection(&selection, None, change)
}

#[cfg(target_os = "linux")]
#[test]
fn a_marked_folder_goes_to_the_trash_and_its_sibling_stays() {
    use crate::journal::Outcome;

    let (mut workshop, [film, sibling]) = see_films();
    choose(&mut workshop, &["videos/2019"]);
    let applied = send(&workshop);
    assert_eq!(*applied.outcome("videos/2019"), Outcome::Trashed);
    assert!(!film.exists() && sibling.exists());
    let waiting = workshop.home.path(".local/share/Trash/files/2019/a.mkv");
    assert_eq!(fs::read(waiting).unwrap().len(), 10_000);
    let report = &applied.report;
    assert_eq!(
        (report.removed, report.trashed, report.freed.known_bytes()),
        (0, 1, 0)
    );
    let journal = workshop.read_journal();
    let end = journal.lines().last().unwrap();
    assert!(end.contains("\"tool\":\"analyze\""), "{end}");
    assert!(end.contains("\"outcome\":\"trashed\",\"bytes\":0"), "{end}");
}

#[cfg(target_os = "linux")]
#[test]
fn what_is_written_at_the_very_last_moment_goes_whole_and_is_told() {
    use crate::exec::removal::race::{Step, interfere};

    for is_written in [true, false] {
        let (mut workshop, [film, _]) = see_films();
        choose(&mut workshop, &["videos/2019"]);
        let late = workshop.home.path("videos/2019/only-copy.txt");
        let change = move |step| {
            if step == Step::MovingToTrash && is_written {
                fs::write(&late, "unique").unwrap();
            }
        };
        let (applied, _) = interfere(change, || send(&workshop));
        assert!(!film.exists());
        let waiting = workshop.home.path(".local/share/Trash/files/2019");
        assert_eq!(waiting.join("only-copy.txt").exists(), is_written);
        let told = &applied.report.changed_on_the_way;
        assert_eq!(told.len(), usize::from(is_written));
        assert!(told.iter().all(|label| label == "videos/2019"));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn two_names_of_one_file_that_were_marked_together_both_go() {
    let (mut workshop, [film, _]) = see_films();
    fs::hard_link(&film, workshop.home.path("videos/2020/same.mkv")).unwrap();
    let places = ["videos/2019/a.mkv", "videos/2020/same.mkv"];
    choose(&mut workshop, &places);
    workshop.plan.items[1].blocked_by = vec![places[0].into()];
    std::thread::sleep(std::time::Duration::from_millis(20));
    let report = send(&workshop).report;
    assert_eq!((report.trashed, report.skipped), (2, 0));
    assert!(report.changed_on_the_way.is_empty() && report.not_looked_at_again.is_empty());
}

#[test]
fn what_changed_after_the_last_question_stays() {
    let (mut workshop, [film, sibling]) = see_films();
    choose(&mut workshop, &["videos/2019", "videos/2020/b.mkv"]);
    let late = workshop.home.path("videos/2019/only-copy.txt");
    let (late_too, sibling_too) = (late.clone(), sibling.clone());
    let change = move |_: &Workshop| {
        fs::write(late_too, "unique").unwrap();
        fs::write(sibling_too, "edited").unwrap();
    };
    let applied = send_after(&workshop, change);
    for place in ["videos/2019", "videos/2020/b.mkv"] {
        let reason = applied.explain_skip(place);
        assert!(reason.contains("changed since you saw it"), "{reason}");
    }
    assert!(film.exists() && late.exists());
    assert_eq!(fs::read_to_string(sibling).unwrap(), "edited");
}

#[test]
fn the_home_its_first_folders_and_ssh_are_refused() {
    let (mut workshop, [film, _]) = see_films();
    let key = workshop.home.create_file("videos/backup/.ssh/id");
    let own_key = workshop.home.create_file(".ssh/id");
    let places = [
        "videos",
        ".ssh",
        ".ssh/id",
        "videos/backup",
        "videos/backup/.ssh",
    ];
    choose(&mut workshop, &places);
    let home = workshop.home.dirs.home.clone();
    let mut above = mark_in(&workshop.home, "videos");
    above.path.clone_from(&home);
    let mut plan = plan_removal(Path::new("/"), &[above]);
    plan.items[0].id = "home".into();
    workshop.add_item(plan.items.remove(0));
    let applied = send(&workshop);
    for place in places.iter().chain(&["home"]) {
        let reason = applied.explain_skip(place);
        let expected = [
            "never removes",
            "which is selected too",
            "would also remove",
        ];
        let is_refused = expected.iter().any(|expected| reason.contains(expected));
        assert!(is_refused, "{place}: {reason}");
    }
    assert!(film.exists() && key.exists() && own_key.exists());
}

#[test]
fn a_kept_folder_is_refused() {
    let (mut workshop, [film, _]) = see_films();
    workshop.keep = vec![workshop.home.path("videos/2019")];
    for place in ["videos/2019", "videos/2019/a.mkv"] {
        workshop.plan.items.clear();
        choose(&mut workshop, &[place]);
        let applied = send(&workshop);
        let reason = applied.explain_skip(place);
        assert!(reason.contains("keep list"), "{reason}");
        assert!(film.exists());
    }
}

#[test]
fn nothing_is_removed_instead_when_there_is_no_trash() {
    let (mut workshop, [film, _]) = see_films();
    workshop.trash = Trash::closed();
    choose(&mut workshop, &["videos/2019"]);
    let applied = send(&workshop);
    let reason = applied.explain_skip("videos/2019");
    assert!(reason.contains("cannot go to the Trash"), "{reason}");
    assert!(film.exists());
}

#[cfg(target_os = "linux")]
#[test]
fn the_trash_of_another_disk_is_refused_and_nothing_is_removed() {
    use crate::platform::metadata;
    use crate::safety::tests::fixtures::report_not_run;

    let (mut workshop, [film, _]) = see_films();
    let other_disk = tempfile::TempDir::new_in("/dev/shm");
    let other_disk = other_disk.ok().filter(|folder| {
        let volume = |path: &Path| metadata(path).unwrap().identity.volume;
        volume(folder.path()) != volume(&film)
    });
    let Some(other_disk) = other_disk else {
        return report_not_run("no other disk is mounted at /dev/shm");
    };
    workshop.trash = Trash::at(&other_disk.path().join("Trash"));
    choose(&mut workshop, &["videos/2019"]);
    let applied = send(&workshop);
    let reason = applied.explain_skip("videos/2019");
    assert!(reason.contains("another disk"), "{reason}");
    assert!(film.exists());
    assert_eq!(fs::read_dir(other_disk.path()).unwrap().count(), 0);
}
