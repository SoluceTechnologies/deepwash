use super::computer::TestComputer;
use crate::exec::{FAILED_SERVICES, FAILED_SERVICES_OF_THE_USER};
use crate::safety::System;
use crate::upkeep::checks::linux::dns;
use crate::upkeep::table::list_rows;
use crate::upkeep::task::Row;
use crate::upkeep::{Finding, Need};

fn find<'a>(findings: &'a [Finding], id: &str) -> &'a Need {
    let mut findings = findings.iter();
    &findings.find(|finding| finding.task.id == id).unwrap().need
}

#[test]
fn a_check_that_fails_is_unknown_and_stops_no_other() {
    let mut computer = TestComputer::with_systemd();
    computer.fail(&FAILED_SERVICES);
    computer.answer(&FAILED_SERVICES_OF_THE_USER, "");
    let rows = list_rows(System::Linux);
    let findings = computer.check_all(rows);
    assert_eq!(findings.len(), rows.len());
    let Need::Unknown(why) = find(&findings, "failed-services") else {
        panic!("{findings:#?}");
    };
    assert!(why.contains("made-up failure"));
    let other = find(&findings, "failed-user-services");
    assert!(matches!(other, Need::NotNeeded(_)));
}

#[test]
fn a_check_that_panics_is_unknown_and_stops_no_other() {
    let tasks = list_rows(System::MacOs);
    let rows: &'static [Row] = Box::leak(Box::new([
        Row {
            check: |_| panic!("made-up defect"),
            task: tasks[0].task,
        },
        Row {
            check: dns::check,
            task: tasks[1].task,
        },
    ]));
    let findings = TestComputer::new().check_all(rows);
    assert_eq!(findings.len(), 2);
    let broken = find(&findings, rows[0].task.id);
    assert!(matches!(broken, Need::Unknown(why) if why.contains("defect")));
    let other = find(&findings, rows[1].task.id);
    assert!(matches!(other, Need::DoesNotApply(_)));
}

#[test]
fn after_a_cancel_nothing_is_called_fine() {
    let computer = TestComputer::with_systemd();
    computer.cancel.cancel();
    for finding in computer.check_all(list_rows(System::Linux)) {
        assert!(matches!(finding.need, Need::Unknown(_)), "{finding:?}");
    }
}

#[test]
fn a_cancel_in_the_middle_of_a_check_is_not_called_fine() {
    let mut computer = TestComputer::with_systemd();
    let cancel = computer.cancel.clone();
    computer.answer_with(&FAILED_SERVICES, move |_| {
        cancel.cancel();
        Ok(Vec::new())
    });
    let rows = list_rows(System::Linux);
    let position = rows.iter().position(|row| row.task.id == "failed-services");
    let position = position.unwrap();
    let findings = computer.check_all(&rows[position..=position]);
    assert!(matches!(findings[0].need, Need::Unknown(_)));
}
