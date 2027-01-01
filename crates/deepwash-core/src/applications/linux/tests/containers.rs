use crate::applications::TraceKind;
use crate::applications::linux::list;
use crate::applications::tests::machine::TestMachine;

fn can_tell(machine: &TestMachine) -> bool {
    let installed = machine.list(list);
    let mut problems = installed.unreadable.iter();
    let says_so = problems.any(|problem| problem.why.contains("in a container"));
    let kinds = [TraceKind::FlatpakData, TraceKind::SnapData];
    let can_tell = kinds.map(|kind| installed.can_tell_what_is_gone(kind));
    assert_eq!(can_tell, [!says_so; 2]);
    !says_so
}

#[test]
fn nothing_is_told_inside_a_container() {
    assert!(can_tell(&TestMachine::new()));
    for mark in [
        "run/.containerenv",
        ".dockerenv",
        "run/systemd/container",
        "run/host/container-manager",
    ] {
        let machine = TestMachine::new();
        machine.write(mark, "");
        assert!(!can_tell(&machine), "{mark}");
    }
    let mut machine = TestMachine::new();
    machine.variables.push(("container", "oci".into()));
    assert!(!can_tell(&machine));
}
