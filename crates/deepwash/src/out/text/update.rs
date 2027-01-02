use deepwash_core::exec::InstallSource;
use deepwash_core::sanitize::clean_text;
use deepwash_core::update::{PROJECT, Version, locate_page_of};

use crate::commands::UpdateReport;

const WHY_NOT_APT: &str =
    "apt reads all its lists again, and may upgrade what Deepwash needs as well";
const WHY_NOT_CARGO: &str =
    "Cargo downloads and builds all that Deepwash needs, which takes some minutes";
const WHY_NOT_HOMEBREW: &str =
    "Homebrew may also upgrade other formulas, and removes old files when it is done";

pub fn describe_installed(report: &UpdateReport) -> String {
    let source = match &report.program.source {
        Ok(InstallSource::Homebrew(_)) => "installed with Homebrew".into(),
        Ok(InstallSource::Cargo(_)) => "installed with Cargo".into(),
        Ok(InstallSource::Apt) => "installed with apt".into(),
        Ok(InstallSource::AnotherPackage(package)) => format!("from the package '{package}'"),
        Ok(InstallSource::ByHand) => "a file that no package manager knows".into(),
        Err(why) => format!("it is not known how it was installed: {why}"),
    };
    let file = report.program.file.as_ref();
    let file = file.map(|file| format!("  {}\n", clean_text(file.as_os_str())));
    format!(
        "Installed: {} ({})\n{}",
        report.installed,
        clean_text(source.as_ref()),
        file.unwrap_or_default()
    )
}

pub fn describe_newest(report: &UpdateReport) -> String {
    let Some(newest) = &report.newest else {
        return format!("You can look yourself: {PROJECT}/releases\n");
    };
    if let Some(newer) = report.find_newer() {
        let page = locate_page_of(newer);
        let steps = describe_steps(report, newer);
        return format!(
            "Newest:    {newer}\n\nWhat is new: {page}\n{steps}\nNothing was changed.\n"
        );
    }
    let judgement = if *newest == report.installed {
        "This is the newest version."
    } else {
        "Yours is newer than that."
    };
    format!("Newest:    {newest}\n\n{judgement}\n")
}

fn describe_steps(report: &UpdateReport, newer: &Version) -> String {
    let source = report.program.source.as_ref().ok();
    let why = match source {
        Some(InstallSource::Apt) => WHY_NOT_APT,
        Some(InstallSource::Cargo(_)) => WHY_NOT_CARGO,
        _ => WHY_NOT_HOMEBREW,
    };
    if let Some(command) = report.write_command() {
        let command = clean_text(command.as_ref());
        return format!(
            "\nTo get it, run:\n  {command}\nDeepwash does not run it itself: {why}. A package manager may have the new version some days later than that page.\n"
        );
    }
    if let Some(InstallSource::AnotherPackage(package)) = source {
        let package = clean_text(package.as_ref());
        return format!(
            "\nTo get it, upgrade the package '{package}' with your package manager, which may have it some days later than that page.\n"
        );
    }
    let file = report.program.file.as_ref();
    let place = file.map_or("your program".into(), |file| {
        format!("'{}'", clean_text(file.as_os_str()))
    });
    let ready = if newer.is_a_beta() {
        " When it holds none yet, this version is still being prepared."
    } else {
        ""
    };
    format!(
        "\nTo get it:\n  1. Take the archive of your system from that page.{ready}\n  2. Check that this project built it: gh attestation verify ARCHIVE --repo SoluceTechnologies/deepwash\n  3. Close every Deepwash, then put the new program in the place of {place}.\n"
    )
}
