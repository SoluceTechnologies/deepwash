use crate::applications::linux::list;
use crate::applications::tests::machine::{TestMachine, find, list_names};
use crate::applications::{Identifier, Source, TraceKind};
use crate::exec::SNAPS;
use crate::model::Size;

const SNAP_LIST: &str = include_str!("../../../../tests/fixtures/applications/snap-2.78-list.txt");
const SNAP_ENTRY: &str = "var/lib/snapd/desktop/applications/acme-draw_acme-draw.desktop";

#[test]
fn snaps_are_read_from_their_recorded_answer() {
    let mut machine = TestMachine::new();
    machine.answer(&SNAPS, SNAP_LIST);
    machine.add_entry(SNAP_ENTRY, "Acme Draw", "");
    machine.write("snap/bin/acme-tool.helper", "");
    machine.write("var/lib/snapd/snaps/acme-draw_96.snap", vec![1; 50_000]);
    machine.write("var/lib/snapd/snaps/acme-draw_97.snap", vec![1; 50_000]);
    let installed = machine.list(list);
    assert!(installed.can_tell_what_is_gone(TraceKind::SnapData));
    assert_eq!(
        list_names(&installed.applications),
        ["Acme Draw", "acme-tool"]
    );
    let draw = find(&installed.applications, "Acme Draw");
    assert_eq!(draw.source, Source::Snap);
    assert_eq!(draw.publisher.as_deref(), Some("acmecrafters"));
    assert_eq!(draw.identifiers, [Identifier::SnapName("acme-draw".into())]);
    assert!(matches!(draw.size, Size::Estimated(100_000..)), "{draw:?}");
}

#[test]
fn a_snap_that_others_need_or_that_starts_nothing_is_not_an_application() {
    let mut machine = TestMachine::new();
    machine.answer(&SNAPS, SNAP_LIST);
    machine.write("snap/bin/snapd", "");
    let installed = machine.list(list);
    assert_eq!(installed.applications, []);
    let others = list_names(&installed.others);
    for name in ["acme-toolkit", "base24", "snapd", "acme-local"] {
        assert!(others.contains(&name), "{name}");
    }
}

#[test]
fn a_second_copy_of_a_snap_keeps_its_own_entry() {
    let mut machine = TestMachine::new();
    let copy = "acme-draw_work  2.1  97  latest/stable  acme  -\n";
    machine.answer(&SNAPS, &format!("{SNAP_LIST}{copy}"));
    machine.add_entry(SNAP_ENTRY, "Acme Draw", "");
    machine.add_entry(
        "var/lib/snapd/desktop/applications/acme-draw+work_acme-draw.desktop",
        "Acme Draw (work)",
        "",
    );
    let installed = machine.list(list);
    let copy = find(&installed.applications, "Acme Draw (work)");
    let name = Identifier::SnapName("acme-draw_work".into());
    assert_eq!(copy.identifiers, [name]);
    find(&installed.applications, "Acme Draw");
}

#[test]
fn a_missing_snap_program_is_an_answer_only_when_no_snap_left_anything() {
    let can_tell = |machine: &TestMachine| {
        let installed = machine.list(list);
        installed.can_tell_what_is_gone(TraceKind::SnapData)
    };
    let machine = TestMachine::new();
    assert!(can_tell(&machine));
    std::fs::create_dir(machine.home.join("snap")).unwrap();
    assert!(can_tell(&machine));
    for place in ["home/lena/snap/acme/1/a", "var/lib/snapd/snaps/acme_1.snap"] {
        let machine = TestMachine::new();
        machine.write(place, "");
        assert!(!can_tell(&machine), "{place}");
    }
    let mut failing = TestMachine::new();
    failing.fail(&SNAPS);
    assert!(!can_tell(&failing));
}
