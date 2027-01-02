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
        Some("sudo apt-get update && sudo apt-get install --only-upgrade deepwash"),
        Some("brew upgrade deepwash"),
        Some("cargo install --locked --root /place deepwash"),
        None,
        None,
        None,
    ];
    for (source, command) in list_sources().into_iter().zip(expected) {
        let report = make_report(source, "2.0.0", "2.0.1");
        assert_eq!(report.write_command().as_deref(), command);
        let text = describe_newest(&report);
        assert!(text.contains(command.unwrap_or("To ")), "{text}");
        assert!(text.contains("Nothing was changed."), "{text}");
        assert!(text.contains("/releases/tag/2.0.1"), "{text}");
    }
}

#[test]
fn a_beta_comes_from_its_page_or_from_git_and_never_from_a_stable_channel() {
    for source in list_sources() {
        let report = make_report(source.clone(), "2.0.0-beta.1", "2.0.0-beta.2");
        let command = report.write_command();
        if source != Ok(InstallSource::Cargo("/place".into())) {
            assert_eq!(command, None, "{source:?}");
            continue;
        }
        let command = command.unwrap();
        assert!(command.contains("--git https://github.com/"), "{command}");
        assert!(
            command.ends_with("--tag 2.0.0-beta.2 deepwash"),
            "{command}"
        );
    }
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
