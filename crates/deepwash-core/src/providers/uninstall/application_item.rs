use super::services::Service;
use super::verdict::{Verdict, find_name};
use crate::applications::{Application, Identifier, Source};
use crate::exec::{write_an_uninstaller, write_with_variables};
use crate::model::{Item, OwnerCommand, State, Target, Tool, WhyNotAvailable};
use crate::providers::WHAT_GOES;
use crate::providers::folder_reasons::{describe_reasons, identify};
use crate::sanitize::escape_text;

pub(super) const START_OF_AN_APPLICATION: &str = "application";
const PACKAGE: &str = "Package";
const REGISTRY_KEY: &str = "Registry key";
const WINDOW: &str = "Window";
const STOPS_FIRST: &str = "Stops first";
pub(super) const STARTS: &str = "Starts";
const IDENTIFIER: &str = "Identifier";
pub(super) const VERSION: &str = "Version";
const STAYS: &str = "What stays";
const MAY_GO_TOO: &str = "May go too";
const RIGHTS: &str = "Rights";
const ADMINISTRATOR: &str = "administrator";

pub(super) fn identify_application(application: &Application) -> Option<String> {
    let mut identifiers = application.identifiers.iter();
    let key = identifiers.find_map(|identifier| match identifier {
        Identifier::RegistryKey(key) => Some(escape_text(key.write().as_ref())),
        _ => None,
    });
    let is_named_by_its_key = key.is_some();
    let name = key.or_else(|| find_name(application).map(str::to_string))?;
    let source = name_source(application.source);
    let place = application.place.as_deref();
    let has_copies = application.source == Source::Bundle;
    let place = place.filter(|_| application.locked.is_some() || has_copies);
    let place = place.filter(|_| !is_named_by_its_key);
    let place = place.map(|place| format!("@{}", identify(place)));
    let place = place.unwrap_or_default();
    Some(format!("{START_OF_AN_APPLICATION}:{source}:{name}{place}"))
}

pub(super) fn describe_verdict(verdict: Verdict) -> Option<Item> {
    let application = verdict.application;
    let state = match &verdict.objection {
        Some(objection) => State::Skipped(WhyNotAvailable::new(
            objection.to_string(),
            objection.say_in_short(),
        )),
        None => State::Available,
    };
    Some(Item {
        id: identify_application(application)?,
        tool: Tool::Uninstall,
        group: name_source(application.source).to_string(),
        label: application.name.clone(),
        details: list_details(&verdict),
        reasons_not_ticked: describe_reasons(&verdict.doubts),
        size: verdict.size,
        risk: verdict.find_risk(),
        target: verdict.target,
        preselected: false,
        state,
        last_used: application.last_used,
        blocked_by: Vec::new(),
        stops_first: list_items(&verdict.services),
    })
}

pub(super) fn list_items(services: &[Service]) -> Vec<Item> {
    let services = services.iter();
    services.map(|service| service.item.clone()).collect()
}

fn list_details(verdict: &Verdict) -> Vec<(String, String)> {
    let application = verdict.application;
    let goes = (!verdict.what_goes.is_empty()).then(|| verdict.what_goes.join(", "));
    let stays = goes.as_ref().and(name_what_stays(application.source));
    let stays = stays.map(|stays| {
        let files = verdict.files_that_stay.iter();
        let all = [stays.to_string()].into_iter().chain(files.cloned());
        all.collect::<Vec<_>>().join("; ")
    });
    let stopped = verdict.services.iter().filter_map(|service| {
        let command = write_what_starts(&service.item.target)?;
        Some(format!("{}, with: {command}", service.item.label))
    });
    let stopped: Vec<String> = stopped.collect();
    let stopped = (!stopped.is_empty()).then(|| stopped.join("; "));
    let may_go_too = goes.as_ref().and(name_what_may_go_too(application.source));
    let rights = verdict.target.needs_a_password();
    let details = [
        (
            name_kind(application.source),
            Some(verdict.name.to_string()),
        ),
        (VERSION, application.version.clone()),
        (WHAT_GOES, goes),
        (STOPS_FIRST, stopped),
        (WINDOW, name_window(&verdict.target).map(str::to_string)),
        (MAY_GO_TOO, may_go_too.map(str::to_string)),
        (STAYS, stays),
        (RIGHTS, rights.then(|| ADMINISTRATOR.to_string())),
        (STARTS, write_what_starts(&verdict.target)),
    ];
    let given = details.into_iter();
    given
        .filter_map(|(key, value)| Some((key.to_string(), value?)))
        .collect()
}

fn name_kind(source: Source) -> &'static str {
    match source {
        Source::Bundle => IDENTIFIER,
        Source::Registered => REGISTRY_KEY,
        _ => PACKAGE,
    }
}

pub(super) fn name_source(source: Source) -> &'static str {
    match source {
        Source::Apt => "apt",
        Source::Dnf => "dnf",
        Source::Zypper => "zypper",
        Source::Pacman => "pacman",
        Source::Snap => "snap",
        Source::Flatpak { user: false } => "flatpak",
        Source::Flatpak { user: true } => "flatpak-user",
        Source::Cask => "cask",
        Source::AppImage => "appimage",
        Source::DesktopEntry => "desktop-entry",
        Source::Bundle => "bundle",
        Source::Registered => "registered",
        Source::Store => "store",
    }
}

pub(super) fn write_what_starts(target: &Target) -> Option<String> {
    let words = target.find_command_line()?;
    let Target::Owner { command, .. } = target else {
        return None;
    };
    let text = match command {
        OwnerCommand::RegisteredUninstaller => write_an_uninstaller(words),
        _ => write_with_variables(words, target.list_variables_passed_on()),
    };
    (!text.is_empty()).then_some(text)
}

const WINDOW_OF_AN_UNINSTALLER: &str = "its own uninstaller opens and asks there. Windows may ask for the rights first. It may restart the computer. One that writes in a console shows nothing, because Deepwash does not read it";
const WINDOW_OF_THE_INSTALLER: &str = "Windows Installer shows its progress and has no button to cancel. Windows may ask for the rights first. It does not restart the computer by itself";

fn name_window(target: &Target) -> Option<&'static str> {
    let Target::Owner { command, .. } = target else {
        return None;
    };
    match command {
        OwnerCommand::RegisteredUninstaller => Some(WINDOW_OF_AN_UNINSTALLER),
        OwnerCommand::MsiRemove => Some(WINDOW_OF_THE_INSTALLER),
        _ => None,
    }
}

fn name_what_may_go_too(source: Source) -> Option<&'static str> {
    match source {
        Source::Dnf => {
            Some("what a plugin of DNF adds. Deepwash tells afterwards if anything else went")
        }
        Source::Registered => {
            Some("whatever its uninstaller decides, such as its settings. Nobody can tell before")
        }
        Source::Store => Some("its parts, and the frameworks that no other application needs"),
        Source::Flatpak { .. } => Some(
            "a runtime that is out of support, when nothing needs it any more. Flatpak decides, and does not tell before",
        ),
        _ => None,
    }
}

fn name_what_stays(source: Source) -> Option<&'static str> {
    match source {
        Source::Apt => Some(
            "its settings in /etc, its files in your home folder, and the packages that only it needed",
        ),
        Source::Dnf | Source::Zypper => Some(
            "the settings that you changed, as .rpmsave files, its files in your home folder, and the packages that only it needed",
        ),
        Source::Pacman => Some(
            "the settings that you changed, as .pacsave files, its files in your home folder, and the packages that only it needed",
        ),
        Source::Bundle => Some(
            "its settings and its data, unless you choose them too, and the helpers that it copied elsewhere, such as in /Library/PrivilegedHelperTools",
        ),
        Source::Flatpak { .. } => Some(
            "its data in ~/.var/app, unless you choose it too, and its extensions, such as translations",
        ),
        _ => None,
    }
}
