use std::path::{Path, PathBuf};

use super::fixtures::{Applied, Workshop};
use crate::journal::Outcome;
use crate::model::Method::{Delete, EmptyContents, Trash};
use crate::model::{Method, Plan, Selection, Ticks};
use crate::safety::tests::fixtures::with_method;

const AROUND: &str = "debug/app";
const INSIDE: &str = "held/file";

fn locate(target: &Path, place: &str) -> PathBuf {
    if place.is_empty() {
        target.to_path_buf()
    } else {
        target.join(place)
    }
}

struct Nested {
    workshop: Workshop,
    target: PathBuf,
}

impl Nested {
    fn new() -> Self {
        let workshop = Workshop::new();
        let home = &workshop.home;
        home.create_file(&format!("projects/app/target/{AROUND}"));
        home.create_file(&format!("projects/app/target/{INSIDE}"));
        let target = home.path("projects/app/target");
        Self { workshop, target }
    }

    fn add(&mut self, id: &str, folder: &Path, method: Method) {
        self.workshop.add_folder(id, folder);
        let item = self.workshop.plan.items.pop().unwrap();
        self.workshop.add_item(with_method(item, method));
    }

    fn apply_as_if_every_item_could_be_ticked(&self) -> Applied {
        let mut selection = Selection::default();
        for item in &self.workshop.plan.items {
            let alone = Plan {
                items: vec![item.clone()],
                ..Plan::default()
            };
            let mut ticks = Ticks::read(&alone, &selection);
            ticks.tick(&alone, &mut selection, [0]);
        }
        self.workshop.apply_selection(&selection, None, |_| {})
    }

    fn list_what_is_left(&self) -> [bool; 3] {
        ["held", INSIDE, AROUND].map(|name| self.target.join(name).exists())
    }

    fn list_ways_to_the_target(&self) -> Vec<PathBuf> {
        let mut ways = vec![self.target.clone()];
        if cfg!(unix) {
            let link = self.workshop.home.path("projects/alias");
            #[cfg(unix)]
            std::os::unix::fs::symlink(self.workshop.home.path("projects/app"), &link).unwrap();
            ways.push(link.join("target"));
        }
        ways
    }
}

fn check(holder: Method, held: (&str, Method), left: [bool; 3], is_refused: bool) {
    let (place, held) = held;
    for way in 0..Nested::new().list_ways_to_the_target().len() {
        let mut nested = Nested::new();
        let way = nested.list_ways_to_the_target().swap_remove(way);
        let target = nested.target.clone();
        nested.add("held one", &locate(&way, place), held);
        nested.add("holder", &target, holder);
        let applied = nested.apply_as_if_every_item_could_be_ticked();
        let case = format!(
            "{holder:?} around {held:?} at '{}'",
            locate(&way, place).display()
        );
        assert_eq!(nested.list_what_is_left(), left, "{case}");
        let reason = applied.explain_skip("holder");
        assert_eq!(
            reason.contains("'held one'"),
            is_refused,
            "{case}: {reason}"
        );
        assert!(!is_refused || !applied.list_started().contains(&"holder"));
    }
}

const ALL_STAYS: [bool; 3] = [true, true, true];
const ONLY_THE_HELD_CONTENTS_GO: [bool; 3] = [true, false, true];
const WHAT_IS_HELD_GOES_TO_THE_TRASH: [bool; 3] = if cfg!(target_os = "linux") {
    [false, false, true]
} else {
    ALL_STAYS
};

#[test]
fn what_must_go_to_the_trash_is_never_removed_by_what_holds_it() {
    for holder in [Delete, EmptyContents] {
        let left = WHAT_IS_HELD_GOES_TO_THE_TRASH;
        check(holder, ("held", Trash), left, true);
        check(holder, ("", Trash), ALL_STAYS, true);
    }
}

#[test]
fn a_folder_that_must_stay_never_goes_with_what_holds_it() {
    for holder in [Delete, EmptyContents, Trash] {
        check(
            holder,
            ("held", EmptyContents),
            ONLY_THE_HELD_CONTENTS_GO,
            true,
        );
    }
}

#[test]
fn nothing_is_removed_for_good_at_a_place_with_two_methods() {
    check(Delete, ("", EmptyContents), ALL_STAYS, true);
    check(EmptyContents, ("", Delete), ALL_STAYS, true);
    check(Trash, ("", Delete), ALL_STAYS, true);
    check(Trash, ("", EmptyContents), ALL_STAYS, true);
}

#[test]
fn what_goes_to_the_trash_takes_what_it_holds_along() {
    for held in [Delete, Trash] {
        let mut nested = Nested::new();
        let target = nested.target.clone();
        nested.add("held one", &target.join("held"), held);
        nested.add("holder", &target, Trash);
        let applied = nested.apply_as_if_every_item_could_be_ticked();
        assert!(applied.explain_skip("held one").contains("it is inside"));
        if cfg!(target_os = "linux") {
            assert_eq!(*applied.outcome("holder"), Outcome::Trashed);
            assert_eq!(nested.list_what_is_left(), [false; 3]);
            let trash = nested.workshop.home.path(".local/share/Trash/files/target");
            assert!(trash.join(INSIDE).exists() && trash.join(AROUND).exists());
        } else {
            assert_eq!(nested.list_what_is_left(), ALL_STAYS);
        }
    }
}

#[test]
fn the_same_folder_emptied_twice_is_emptied_once() {
    let mut nested = Nested::new();
    let target = nested.target.clone();
    nested.add("first", &target, EmptyContents);
    nested.add("again", &target, EmptyContents);
    let applied = nested.apply_as_if_every_item_could_be_ticked();
    assert_eq!(*applied.outcome("first"), Outcome::Removed);
    assert!(applied.explain_skip("again").contains("the same as"));
    assert!(target.exists());
    assert_eq!(nested.list_what_is_left(), [false; 3]);
}

#[test]
fn what_goes_to_the_trash_leaves_a_refused_item_where_it_is() {
    let mut nested = Nested::new();
    let target = nested.target.clone();
    nested.add("inner", &target.join("held"), Trash);
    nested.add("middle", &target, Delete);
    nested.add("outer", target.parent().unwrap(), Trash);
    let applied = nested.apply_as_if_every_item_could_be_ticked();
    assert!(applied.explain_skip("middle").contains("'inner'"));
    let reason = applied.explain_skip("outer");
    assert!(reason.contains("'middle', which stays"), "{reason}");
    assert_eq!(nested.list_what_is_left(), WHAT_IS_HELD_GOES_TO_THE_TRASH);
}
