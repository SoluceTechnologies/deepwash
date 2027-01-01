use super::fixtures::{TOOL, Workshop};

#[test]
fn folders_that_cannot_be_read_are_counted_in_one_note() {
    let mut workshop = Workshop::new(&[
        ("tool", TOOL),
        ("other", "paths.linux = ['~/.cache/other']"),
        ("web", "paths.linux = ['~/.web/*/Cache']"),
    ]);
    workshop.write(".cache/tool/entry");
    workshop.write(".web/Default/Cache/entry");
    let offered = workshop.scan().items;
    workshop.disk.denied = vec![workshop.path(".cache"), workshop.path(".web")];
    let plan = workshop.scan();
    assert!(plan.items.is_empty());
    assert!(plan.is_incomplete);
    assert_eq!(plan.notes.len(), 1, "{:?}", plan.notes);
    assert!(plan.notes[0].starts_with("2 folders"), "{:?}", plan.notes);
    for item in &offered {
        workshop.refuse(item, "could not be read");
    }
}

#[cfg(unix)]
#[test]
fn a_partly_readable_cache_is_at_least_and_not_ticked() {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;

    use super::fixtures::list_reasons;
    use crate::model::{Risk, Size};
    use crate::platform::is_root_user;
    use crate::safety::tests::fixtures::report_not_run;

    if is_root_user() {
        return report_not_run("the administrator can read every folder");
    }
    let workshop = Workshop::new(&[("tool", TOOL)]);
    workshop.write(".cache/tool/entry");
    workshop.write(".cache/tool/closed/entry");
    let readable = workshop.find_only();
    let closed = workshop.path(".cache/tool/closed");
    fs::set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();
    let item = workshop.find_only();
    let refusal = workshop.ask_guard(&readable);
    fs::set_permissions(&closed, Permissions::from_mode(0o700)).unwrap();
    assert!(matches!(item.size, Size::AtLeast(_)), "{item:?}");
    assert!(!item.preselected);
    assert_eq!(item.risk, Risk::Data);
    assert!(list_reasons(&item)[0].contains("could not be read"));
    assert!(refusal.unwrap_err().contains("could not be read"));
}
