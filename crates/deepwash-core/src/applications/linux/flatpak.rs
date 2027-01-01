use crate::applications::fields::{Entries, clean_field, split_columns};
use crate::applications::machine::Machine;
use crate::applications::names::{is_flatpak, is_flatpak_reference};
use crate::applications::{Application, Identifier, Installed, Locked, Source};
use crate::exec::FLATPAKS;
use crate::units::read_human_size;

const OF_THE_USER: &str = "user";
const OF_THE_SYSTEM: &str = "system";

pub(super) fn list(machine: &Machine) -> Installed {
    let source = Source::Flatpak { user: false };
    match machine.ask_about_everything(&FLATPAKS) {
        Ok(Some(answer)) => {
            let flatpaks = read_flatpaks(&answer);
            let mut installed = Installed::default();
            if let Some(why) = flatpaks.explain_damage() {
                installed.add_problem(source, why);
            }
            installed.applications = flatpaks.read;
            installed
        }
        Ok(None) => Installed::default(),
        Err(why) => Installed::failed(source, why),
    }
}

pub(super) fn read_flatpaks(answer: &str) -> Entries<Application> {
    Entries::read_all(answer.lines(), read_flatpak)
}

fn read_flatpak(line: &str) -> Option<Application> {
    let [
        identifier,
        name,
        version,
        origin,
        installation,
        size,
        reference,
    ] = split_columns(line)?;
    if !is_flatpak(identifier) || !is_flatpak_reference(reference) {
        return None;
    }
    let user = installation == OF_THE_USER;
    let is_in_a_usual_place = user || installation == OF_THE_SYSTEM;
    let size: String = size.split_whitespace().collect();
    let name = clean_field(name).unwrap_or_else(|| identifier.to_string());
    Some(Application {
        version: clean_field(version),
        publisher: clean_field(origin),
        size: read_human_size(&size),
        identifiers: vec![
            Identifier::FlatpakId(identifier.to_string()),
            Identifier::Package(reference.to_string()),
        ],
        locked: (!is_in_a_usual_place).then_some(Locked::NoUninstaller),
        ..Application::new(Source::Flatpak { user }, name)
    })
}
