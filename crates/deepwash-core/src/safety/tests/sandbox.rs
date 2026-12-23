use std::ffi::{OsStr, OsString};

use super::fixtures::{GateOptions, TemporaryHome, link_to_folder};
use crate::safety::{Gate, GateError, Refusal};

pub fn open_gate_inside(home: &TemporaryHome, sandbox: &OsStr) -> Gate {
    home.build_gate(GateOptions {
        sandbox: Some(sandbox),
        ..GateOptions::default()
    })
}

#[test]
fn sandbox_refuses_everything_outside() {
    let home = TemporaryHome::new();
    let sandbox = home.create_folder("projects/sandbox");
    let inside = home.create_folder("projects/sandbox/app/target");
    let outside = home.create_folder("projects/other/target");
    let neighbour = home.create_folder("projects/sandbox-other/target");
    let escaping = sandbox.join("app/escape");
    link_to_folder(&home.path("projects/other"), &escaping);
    let gate = open_gate_inside(&home, sandbox.as_os_str());

    assert!(gate.check(&home.describe(&inside)).is_ok());
    for path in [outside, neighbour, sandbox, escaping.join("target")] {
        assert!(
            matches!(
                gate.check(&home.describe(&path)),
                Err(Refusal::OutsideSandbox { .. })
            ),
            "{}",
            path.display()
        );
    }
}

#[test]
fn a_linked_sandbox_is_compared_by_its_real_location() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/real/app/target");
    let link = home.path("projects/link");
    link_to_folder(&home.path("projects/real"), &link);
    let gate = open_gate_inside(&home, link.as_os_str());
    assert!(gate.check(&home.describe(&folder)).is_ok());
}

#[test]
fn an_unusable_sandbox_gives_no_gate() {
    let home = TemporaryHome::new();
    let file = home.create_file("projects/file");
    for value in [
        OsString::new(),
        OsString::from("relative/folder"),
        OsString::from("."),
        home.path("missing").into_os_string(),
        file.into_os_string(),
    ] {
        let outcome = home.build_unguarded_gate(GateOptions {
            sandbox: Some(&value),
            ..GateOptions::default()
        });
        assert!(
            matches!(outcome, Err(GateError::UnusableSandbox { .. })),
            "{}",
            value.display()
        );
    }
}
