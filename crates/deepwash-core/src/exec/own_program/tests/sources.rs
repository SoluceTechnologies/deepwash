use std::os::unix::fs::symlink;

use super::fixtures::Installed;
use crate::exec::{OwnProgram, OwnRemovalError};
use crate::safety::System;

const RECORD: &str = "[v1]\n\"deepwash 2.0.0 (registry+https://example.invalid/index)\" = [\"deepwash\"]\n\"other 1.0.0 (registry+https://example.invalid/index)\" = [\"other\"]\n";

fn read_advice(program: &OwnProgram) -> &str {
    match program {
        OwnProgram::ByHand { what_to_do, .. } => what_to_do,
        other => panic!("{other:?}"),
    }
}

#[test]
fn homebrew_is_known_by_its_record_and_its_command_is_only_printed() {
    let keg = "brew/Cellar/deepwash/2.0.0";
    let mut installed = Installed::at(&format!("{keg}/bin/deepwash"));
    installed.system = System::MacOs;
    assert!(matches!(installed.find_program(), OwnProgram::File { .. }));
    installed
        .home
        .create_file(&format!("{keg}/INSTALL_RECEIPT.json"));
    let program = installed.find_program();
    assert!(read_advice(&program).contains("brew uninstall deepwash"));
}

#[test]
fn cargo_is_known_by_its_record_and_not_by_the_place() {
    let installed = Installed::at("tools/bin/deepwash");
    installed.add_program("user-bin/cargo", "exit 0");
    assert!(matches!(installed.find_program(), OwnProgram::File { .. }));

    let record = installed.home.create_file("tools/.crates.toml");
    std::fs::write(
        &record,
        RECORD.replace("\"deepwash 2", "\"deepwash-other 2"),
    )
    .unwrap();
    assert!(matches!(installed.find_program(), OwnProgram::File { .. }));

    std::fs::write(&record, RECORD).unwrap();
    let OwnProgram::Package {
        command,
        needs_password,
        ..
    } = installed.find_program()
    else {
        panic!("{:?}", installed.find_program());
    };
    let root = installed.home.path("tools");
    assert!(command.ends_with(&format!(
        "cargo uninstall --root {} deepwash",
        root.display()
    )));
    assert!(!needs_password);

    std::fs::write(&record, "[v1").unwrap();
    assert!(read_advice(&installed.find_program()).contains("not known"));
}

#[test]
fn a_manager_that_is_not_there_gives_the_command_to_run() {
    let installed = Installed::at("tools/bin/deepwash");
    let record = installed.home.create_file("tools/.crates.toml");
    std::fs::write(record, RECORD).unwrap();
    let program = installed.find_program();
    assert!(read_advice(&program).contains("cargo uninstall --root"));
}

#[test]
fn a_package_of_debian_goes_through_dpkg_and_names_only_this_package() {
    let installed = Installed::with_apt("exit 0");
    let OwnProgram::Package {
        command,
        needs_password,
        ..
    } = installed.find_program()
    else {
        panic!("{:?}", installed.find_program());
    };
    let root = installed.root.display();
    assert_eq!(
        command,
        format!("sudo {root}/usr/bin/dpkg --remove deepwash")
    );
    assert!(needs_password);
}

#[test]
fn another_package_or_an_answer_that_failed_leaves_the_program() {
    let mut installed = Installed::with_apt("exit 0");
    let of_another = format!("toolbox: {}\n", installed.program.display());
    installed.answer_of_dpkg = Some(Ok(of_another));
    assert!(read_advice(&installed.find_program()).contains("'toolbox'"));
    installed.answer_of_dpkg = Some(Err("the database is damaged".into()));
    assert!(read_advice(&installed.find_program()).contains("damaged"));
    installed.answer_of_dpkg = Some(Ok("deepwash: /usr/bin/another\n".into()));
    assert!(matches!(installed.find_program(), OwnProgram::File { .. }));
}

#[test]
fn a_build_folder_is_never_removed() {
    for mark in [
        "app/target/debug/.cargo-lock",
        "app/target/debug/.fingerprint/one",
        "app/target/debug/deepwash.d",
    ] {
        let installed = Installed::at("app/target/debug/deepwash");
        installed.home.create_file(mark);
        let refused = installed.plan_keeping(false).unwrap_err();
        assert!(
            matches!(refused, OwnRemovalError::BuildFolder { .. }),
            "{refused}"
        );
        assert!(installed.program.exists());
    }
    let inside = Installed::at("app/target/debug/deps/deepwash-0123");
    inside.home.create_file("app/target/debug/.cargo-lock");
    assert!(inside.plan_keeping(false).is_err());
}

#[test]
fn windows_leaves_the_program_to_the_person() {
    let mut installed = Installed::by_hand();
    installed.system = System::Windows;
    assert!(read_advice(&installed.find_program()).contains("Once Deepwash has ended"));
}

#[test]
fn the_file_behind_a_link_is_judged() {
    let mut installed = Installed::at("app/target/release/deepwash");
    installed.home.create_file("app/target/release/.cargo-lock");
    let link = installed.home.create_folder("bin").join("deepwash");
    symlink(&installed.program, &link).unwrap();
    installed.program = link;
    assert!(installed.plan_keeping(false).is_err());
}
