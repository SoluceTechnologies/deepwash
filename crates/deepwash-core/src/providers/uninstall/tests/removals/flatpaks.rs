use std::fs;
use std::path::PathBuf;

use super::fixtures::Removals;
use crate::applications::Source;
use crate::journal::Outcome;
use crate::model::State;
use crate::safety::Guard;

pub const REFERENCE: &str = "org.acme.Draw/x86_64/stable";
const FLATPAK: &str = "printf '%s\\n' \"$*\" \"$FLATPAK_USER_DIR\" > ran; echo done >> order; /bin/rm -r \"$FLATPAK_USER_DIR/app/${5#app/}\"";

fn deploy(removals: &Removals, installation: &str, commit: &str) -> PathBuf {
    let home = removals.system.home.clone();
    let place = home.join(installation).join("app").join(REFERENCE);
    let place = place.join(commit);
    fs::create_dir_all(&place).unwrap();
    let line = format!("{REFERENCE} 1.0 at={}\n", place.display());
    fs::write(removals.system.root.join("installed"), line).unwrap();
    place
}

pub fn prepare(installation: &str) -> Removals {
    let removals = Removals::of(Source::Flatpak { user: true });
    removals.system.add_user_program("flatpak", FLATPAK);
    deploy(&removals, installation, "aaaa");
    removals
}

#[test]
fn a_flatpak_application_goes_alone_from_the_installation_that_was_shown() {
    let mut removals = prepare(".local/share/flatpak");
    let item = removals.find(REFERENCE);
    assert_eq!(item.state, State::Available);
    assert!(!item.target.needs_a_password());
    let too = item.details.iter().find(|(name, _)| name == "May go too");
    assert!(too.unwrap().1.contains("out of support"));
    let applied = removals.apply(&[REFERENCE]);
    let id = removals.identify(REFERENCE);
    assert_eq!(*applied.outcome(&id), Outcome::Removed);
    let folder = removals.system.in_home(".local/share/flatpak");
    let expected = format!(
        "uninstall --noninteractive --no-related --user app/{REFERENCE}\n{}\n",
        folder.display()
    );
    assert_eq!(removals.system.read("ran"), expected);
}

#[test]
fn another_installation_is_never_reached() {
    let removals = prepare("other/flatpak");
    fs::create_dir_all(removals.system.in_home(".local/share/flatpak")).unwrap();
    let why = removals.explain(REFERENCE);
    assert!(why.contains("not the usual one"), "{why}");
    let mut system = prepare(".local/share/flatpak");
    system.source = Source::Flatpak { user: false };
    system.system.add_system_program("flatpak", FLATPAK);
    let why = system.explain(REFERENCE);
    assert!(why.contains("not the usual one"), "{why}");
}

#[test]
fn an_updated_flatpak_application_stays() {
    let mut removals = prepare(".local/share/flatpak");
    removals.workshop.plan = removals.scan();
    deploy(&removals, ".local/share/flatpak", "bbbb");
    let applied = removals.apply_plan(&[REFERENCE]);
    let why = applied.explain_skip(&removals.identify(REFERENCE));
    assert!(why.contains("no longer the ones"), "{why}");
    assert_eq!(removals.count_runs(), 0);
}

#[test]
fn a_kept_folder_inside_the_application_stops_it() {
    let mut removals = prepare(".local/share/flatpak");
    let inside = format!(".local/share/flatpak/app/{REFERENCE}/aaaa/files");
    let inside = removals.system.in_home(&inside);
    fs::create_dir(&inside).unwrap();
    removals.workshop.keep = vec![inside];
    assert!(removals.explain(REFERENCE).contains("keep list"));
}

#[test]
fn root_neither_lists_nor_starts_anything_of_a_person() {
    let mut removals = prepare(".local/share/flatpak");
    let shown = removals.find(REFERENCE);
    assert!(removals.scan().notes.is_empty());
    removals.workshop.owner_tools.act_as_the_administrator(true);
    let plan = removals.scan();
    assert!(plan.items.is_empty(), "{:?}", plan.items);
    assert!(plan.is_incomplete);
    let [note] = &plan.notes[..] else {
        panic!("{:?}", plan.notes);
    };
    assert!(note.contains("runs as root"), "{note}");
    assert!(removals.view().still_ok(&shown).is_err());
    assert!(!removals.system.root.join("ran").exists());
}

#[test]
fn root_sees_what_a_package_manager_holds_for_the_whole_system() {
    let mut removals = Removals::with_apt();
    removals.install("draw", "");
    removals.workshop.owner_tools.act_as_the_administrator(true);
    let item = removals.find("draw");
    assert_eq!(item.state, State::Available);
    assert!(!item.target.needs_a_password());
}
