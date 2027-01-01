use crate::applications::linux::list;
use crate::applications::tests::machine::{TestMachine, find, list_names};
use crate::applications::{Identifier, Locked, Source};
use crate::exec::{FLATPAKS, SNAPS};
use crate::model::Size;

const SNAP_LIST: &str = include_str!("../../../../tests/fixtures/applications/snap-2.78-list.txt");
const FLATPAK_LIST: &str =
    include_str!("../../../../tests/fixtures/applications/flatpak-1.16-list.txt");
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
    assert_eq!(installed.unreadable, []);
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
fn flatpaks_are_read_from_their_recorded_answer() {
    let mut machine = TestMachine::new();
    machine.answer(&FLATPAKS, FLATPAK_LIST);
    let installed = machine.list(list);
    assert_eq!(installed.unreadable, []);
    let [system, user, notes] = &installed.applications[..] else {
        panic!("{installed:?}");
    };
    assert_eq!(system.source, Source::Flatpak { user: false });
    assert_eq!(system.size, Size::Estimated(598_800_000));
    assert_eq!(
        system.identifiers,
        [
            Identifier::FlatpakId("org.acme.Draw".into()),
            Identifier::Package("org.acme.Draw/x86_64/stable".into()),
        ]
    );
    assert_eq!(user.source, Source::Flatpak { user: true });
    assert_eq!(user.locked, None);
    assert_eq!(notes.version, None);
    assert_eq!(notes.locked, Some(Locked::NoUninstaller));
}
