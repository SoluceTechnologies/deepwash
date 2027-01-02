use std::fs::File;
use std::path::Path;
use std::time::{Duration, SystemTime};

use super::bundle_fixtures::{Bundles, Started, find_detail};
use super::flatpaks::{REFERENCE, prepare};
use super::snaps;
use crate::applications::Locked;
use crate::journal::Outcome;
use crate::model::{Item, Method, Plan, Risk, State, Target};
use crate::providers::uninstall::{LEFT_BY_WHAT_IS_GONE, is_left_by_what_is_gone};
use crate::safety::Guard;

const ONE_DAY: Duration = Duration::from_secs(24 * 60 * 60);
const CACHE: &str = "Library/Caches/org.gone.paint";
const SETTINGS: &str = "Library/Preferences/org.gone.paint.plist";

fn make_old(path: &Path, days: u32) {
    if path.is_dir() {
        for entry in std::fs::read_dir(path).unwrap() {
            make_old(&entry.unwrap().path(), days);
        }
    }
    let date = SystemTime::now() - ONE_DAY * days;
    File::open(path).unwrap().set_modified(date).unwrap();
}

fn plant(bundles: &Bundles, days: u32) {
    let home = &bundles.workshop.home;
    home.create_file(&format!("{CACHE}/file"));
    home.create_file(SETTINGS);
    for place in [CACHE, SETTINGS] {
        make_old(&home.path(place), days);
    }
}

fn list_remnants(plan: &Plan) -> Vec<&Item> {
    let items = plan.items.iter();
    items.filter(|item| is_left_by_what_is_gone(item)).collect()
}

fn explain(item: &Item) -> &str {
    match &item.state {
        State::Available => "",
        State::Skipped(why) | State::Protected(why) => &why.text,
    }
}

#[test]
fn what_a_gone_application_left_is_shown_and_never_selected() {
    let bundles = Bundles::new();
    plant(&bundles, 40);
    bundles.plant_leftovers();
    let plan = bundles.scan();
    let remnants = list_remnants(&plan);
    assert_eq!(remnants.len(), 2, "{remnants:?}");
    for (item, place) in remnants.iter().zip([CACHE, SETTINGS]) {
        let place = bundles.workshop.home.path(place);
        assert_eq!(item.id, place.to_str().unwrap());
        assert_eq!(item.group, LEFT_BY_WHAT_IS_GONE);
        assert_eq!(find_detail(item, "Identifier"), "org.gone.paint");
        assert_eq!((item.risk, item.preselected), (Risk::Data, false));
        assert_eq!(explain(item), "");
        let mut reasons = item.list_reasons_not_ticked();
        assert!(reasons.next().unwrap().contains("may still use it"));
        assert!(matches!(
            item.target,
            Target::Path {
                method: Method::Trash,
                ..
            }
        ));
    }
}

#[test]
fn a_recent_trace_keeps_all_of_its_identifier() {
    let bundles = Bundles::new();
    plant(&bundles, 40);
    make_old(&bundles.workshop.home.path(SETTINGS), 20);
    let plan = bundles.scan();
    let remnants = list_remnants(&plan);
    assert_eq!(remnants.len(), 2);
    for item in remnants {
        assert!(explain(item).contains("30 days"), "{item:?}");
        assert!(bundles.view().still_ok(item).is_err());
    }
}

#[cfg(unix)]
#[test]
fn a_part_that_cannot_be_read_says_nothing_about_the_age() {
    use std::fs::{Permissions, set_permissions};
    use std::os::unix::fs::PermissionsExt;

    if rustix::process::geteuid().is_root() {
        return;
    }
    let bundles = Bundles::new();
    plant(&bundles, 40);
    let hidden = bundles
        .workshop
        .home
        .create_folder(&format!("{CACHE}/hidden"));
    make_old(&bundles.workshop.home.path(CACHE), 40);
    set_permissions(&hidden, Permissions::from_mode(0o000)).unwrap();
    let plan = bundles.scan();
    let refusal = bundles.view().still_ok(list_remnants(&plan)[0]);
    set_permissions(&hidden, Permissions::from_mode(0o700)).unwrap();
    for item in list_remnants(&plan) {
        assert!(explain(item).contains("30 days"), "{item:?}");
    }
    assert!(refusal.is_err());
}

#[test]
fn without_a_whole_list_nothing_is_shown_and_one_note_says_why() {
    let bundles = Bundles::new();
    let mut view = bundles.view();
    view.known.as_mut().unwrap().readable_traces.clear();
    assert!(view.scan().notes.is_empty());
    plant(&bundles, 40);
    let plan = view.scan();
    assert!(list_remnants(&plan).is_empty());
    assert!(plan.is_incomplete);
    let notes = plan.notes.iter();
    let notes = notes.filter(|note| note.contains("applications that are gone"));
    assert_eq!(notes.count(), 1, "{:?}", plan.notes);
}

#[test]
fn files_of_macos_agents_and_odd_names_are_in_no_group() {
    let bundles = Bundles::new();
    for place in [
        "Library/Caches/com.apple.made-up/file",
        "Library/Caches/Paint/file",
        "Library/Caches/com.electron.draw/file",
        "Library/LaunchAgents/org.gone.paint.plist",
        "Library/Preferences/org.gone.paint.txt",
        "Library/Application Scripts/group.com.acme.draw/file",
    ] {
        make_old(&bundles.workshop.home.create_file(place), 40);
    }
    let plan = bundles.scan();
    assert!(list_remnants(&plan).is_empty(), "{plan:?}");
}

#[test]
fn the_guard_asks_again_whether_the_identifier_is_free_and_the_place_the_same() {
    let mut bundles = Bundles::new();
    plant(&bundles, 40);
    let plan = bundles.scan();
    let [cache, settings] = list_remnants(&plan)[..] else {
        panic!("{plan:?}");
    };
    for item in [cache, settings] {
        assert_eq!(bundles.view().still_ok(item), Ok(()));
    }
    let place = bundles
        .workshop
        .home
        .create_folder("Applications/Paint.app");
    bundles.add("Paint", "org.Gone.paint").place = Some(place);
    for item in [cache, settings] {
        let why = bundles.view().still_ok(item).unwrap_err();
        assert!(why.contains("'Paint' is installed"), "{why}");
    }
    let back = bundles.installed.applications.pop().unwrap();
    bundles
        .installed
        .others
        .push(crate::applications::Application {
            locked: Some(Locked::NoUninstaller),
            ..back
        });
    assert!(bundles.view().still_ok(cache).is_err());
    bundles.installed.others.clear();
    bundles.add("Tool", "org.gone.paint.tool");
    bundles.workshop.home.create_folder("Applications/Tool.app");
    assert!(bundles.view().still_ok(cache).is_err());
    bundles.installed.applications.pop();
    let path = bundles.workshop.home.path(SETTINGS);
    std::fs::rename(&path, bundles.workshop.home.path("old")).unwrap();
    bundles.workshop.home.create_file(SETTINGS);
    make_old(&path, 40);
    assert!(bundles.view().still_ok(settings).is_err());
    assert_eq!(bundles.view().still_ok(cache), Ok(()));
}

#[test]
fn a_program_that_runs_inside_keeps_the_folder() {
    let bundles = Bundles::new();
    plant(&bundles, 40);
    let program = format!("{CACHE}/program");
    let _running = Started::run(&bundles, &program);
    make_old(&bundles.workshop.home.path(CACHE), 40);
    let plan = bundles.scan();
    let why = explain(list_remnants(&plan)[0]);
    assert!(why.contains("is running"), "{why}");
}

#[test]
fn what_was_chosen_goes_to_the_trash() {
    let mut bundles = Bundles::new();
    bundles.workshop.sandbox = None;
    plant(&bundles, 40);
    let cache = bundles.workshop.home.path(CACHE).display().to_string();
    let applied = bundles.apply_all_of(std::slice::from_ref(&cache), |_| {});
    assert_eq!(*applied.outcome(&cache), Outcome::Trashed);
    assert!(!Path::new(&cache).exists());
    assert!(bundles.workshop.home.path(SETTINGS).exists());
}

#[test]
fn a_flatpak_application_keeps_what_its_identifier_begins() {
    let removals = prepare(".local/share/flatpak");
    let home = &removals.workshop.home;
    for name in [
        "org.acme",
        "org.acme.Draw",
        "org.acme.Draw.Devel",
        "org.gone.Paint",
    ] {
        home.create_file(&format!(".var/app/{name}/config/file"));
        make_old(&home.path(&format!(".var/app/{name}")), 40);
    }
    let plan = removals.scan();
    let remnants = list_remnants(&plan);
    let names: Vec<&str> = remnants.iter().map(|item| item.label.as_str()).collect();
    assert_eq!(names, ["org.gone.Paint"]);
    assert!(plan.items.iter().any(|item| item.label == REFERENCE));
}

#[test]
fn a_snap_that_nobody_can_list_afterwards_is_not_said_to_be_gone() {
    let mut removals = snaps::prepare();
    let script = "if [ \"$1\" = list ]; then
      [ -e order ] && { echo 'cannot talk to snapd' >&2; exit 1; }
      /bin/cat list; exit 0
    fi
    echo \"$2\" >> order";
    removals.system.add_system_program("snap", script);
    let applied = removals.apply(&["draw"]);
    let why = applied.explain_failure(&removals.identify("draw"));
    for part in ["what went is not known", "cannot talk to snapd"] {
        assert!(why.contains(part), "{why}");
    }
}
