use std::path::PathBuf;

use deepwash_core::exec::{InstallSource, InstalledProgram};
use deepwash_core::update::Version;

use super::UpdateReport;
use crate::out::text::{describe_installed, describe_newest};

fn make_report(
    source: Result<InstallSource, String>,
    installed: &str,
    newest: &str,
) -> UpdateReport {
    UpdateReport {
        installed: Version::read(installed).unwrap(),
        program: InstalledProgram {
            file: Some(PathBuf::from("/place/bin/deepwash")),
            source,
        },
        newest: Some(Version::read(newest).unwrap()),
    }
}

fn list_sources() -> [Result<InstallSource, String>; 6] {
    [
        Ok(InstallSource::Apt),
        Ok(InstallSource::Homebrew("deepwash".into())),
        Ok(InstallSource::Cargo("/place".into())),
        Ok(InstallSource::AnotherPackage("toolbox".into())),
        Ok(InstallSource::ByHand),
        Err("the database is damaged".into()),
    ]
}

#[test]
fn each_source_gets_its_command_and_it_is_never_run() {
    let expected = [
        (
            Some("sudo apt-get update && sudo apt-get install --only-upgrade deepwash"),
            "Deepwash does not run it itself: apt",
        ),
        (
            Some("brew upgrade deepwash"),
            "Deepwash does not run it itself: Homebrew",
        ),
        (
            Some("cargo install --locked --root /place deepwash"),
            "Deepwash does not run it itself: Cargo",
        ),
        (
            None,
            "upgrade the package 'toolbox' with your package manager",
        ),
        (None, "in the place of '/place/bin/deepwash'"),
        (None, "What is new"),
    ];
    for (source, (command, told)) in list_sources().into_iter().zip(expected) {
        let report = make_report(source, "2.0.0", "2.0.1");
        assert_eq!(report.write_command().as_deref(), command);
        let text = describe_newest(&report);
        assert!(
            text.contains(command.unwrap_or(told)) && text.contains(told),
            "{text}"
        );
        assert!(text.contains("Nothing was changed."), "{text}");
        assert!(text.contains("/releases/tag/2.0.1"), "{text}");
    }
}

#[test]
fn a_beta_comes_from_its_page_and_never_from_a_command() {
    for source in list_sources() {
        let report = make_report(source.clone(), "2.0.0-beta.1", "2.0.0-beta.2");
        assert_eq!(report.write_command(), None, "{source:?}");
        let text = describe_newest(&report);
        assert!(text.contains("/releases/tag/2.0.0-beta.2"), "{text}");
        for command in ["cargo install", "apt-get", "brew", "package manager"] {
            assert!(!text.contains(command), "{source:?}: {text}");
        }
    }
}

#[test]
fn a_page_without_files_means_wait_and_this_comes_before_everything_else() {
    for newest in ["2.0.0", "2.0.0-beta.2"] {
        for source in list_sources() {
            let text = describe_newest(&make_report(source, "2.0.0-beta.1", newest));
            let page = text.find("/releases/tag/").unwrap();
            let wait = text.find("only source code, this version is not ready: wait.");
            let wait = wait.unwrap_or_else(|| panic!("{text}"));
            let next = text.find("To get it").unwrap_or(text.len());
            assert!(page < wait && wait < next, "{text}");
        }
    }
}

#[test]
fn only_a_copied_file_gets_the_steps_for_an_archive() {
    for newest in ["2.0.0", "2.0.0-beta.2"] {
        for source in list_sources() {
            let is_by_hand = source == Ok(InstallSource::ByHand);
            let text = describe_newest(&make_report(source, "2.0.0-beta.1", newest));
            assert_eq!(text.contains("in the place of"), is_by_hand, "{text}");
        }
    }
}

#[cfg(unix)]
#[test]
fn a_folder_of_cargo_that_is_no_valid_text_gives_no_command() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let root = PathBuf::from(OsStr::from_bytes(b"/caf\xe9"));
    let report = make_report(Ok(InstallSource::Cargo(root)), "2.0.0", "2.0.1");
    assert_eq!(report.write_command(), None);
    assert!(!describe_newest(&report).contains("cargo install"));
}

#[test]
fn what_is_not_newer_gets_no_command() {
    for newest in ["2.0.0", "1.4.0", "2.0.0-beta.3"] {
        for source in list_sources() {
            let report = make_report(source, "2.0.0", newest);
            assert_eq!(report.find_newer(), None);
            assert_eq!(report.write_command(), None);
            assert!(!describe_newest(&report).contains("To get it"));
        }
    }
}

#[test]
fn an_unknown_source_is_told_with_its_reason() {
    let report = make_report(Err("the database is damaged".into()), "2.0.0", "2.0.0");
    let text = describe_installed(&report);
    assert!(text.contains("the database is damaged"), "{text}");
    assert!(text.contains("/place/bin/deepwash"), "{text}");
}
