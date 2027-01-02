use std::path::{Path, PathBuf};

use super::{Leftovers, Search};
use crate::applications::{Application, Identifier, NotLocal, Source};
use crate::safety::Gate;
use crate::sanitize::clean_text;
use crate::scan::Walker;

const BROWSERS: [&str; 6] = [
    "brave",
    "chromium",
    "firefox",
    "opera",
    "vivaldi",
    "librewolf",
];

impl Search<'_> {
    pub fn find_what_forbids_the_removal(
        &self,
        application: &Application,
        gate: &Gate,
        walker: &Walker,
    ) -> Option<String> {
        let in_its_place = self.find_what_stays_in_its_place(application, gate);
        let reason = in_its_place.or_else(|| {
            let leftovers = self.find_left_by(application);
            find_what_stays_of(&leftovers, gate, walker)
        })?;
        let snap = application.identifiers.iter().find_map(read_snap_name);
        Some(match snap {
            Some(snap) => format!("{reason}. {}", advise_about_a_snap(snap)),
            None => reason,
        })
    }

    fn find_what_stays_in_its_place(
        &self,
        application: &Application,
        gate: &Gate,
    ) -> Option<String> {
        let place = application.place.as_deref();
        let place = match application.source {
            Source::Bundle | Source::Cask | Source::Registered => place,
            Source::Flatpak { .. } => place.and_then(Path::parent),
            _ => None,
        }?;
        let explain = |place: &Path, why: &str| match application.source {
            Source::Bundle => {
                let shown = clean_text(place.as_os_str());
                format!("'{shown}' holds what must stay: {why}")
            }
            _ => write_reason(place, why),
        };
        let real = match self.disk.local.resolve(place) {
            Ok(real) => real,
            Err(NotLocal::Missing) => return None,
            Err(problem) => return Some(explain(place, &format!("it {problem}"))),
        };
        if application.source == Source::Registered
            && let Some(around) = self.find_what_it_is_around(place)
        {
            let shown = clean_text(around.as_os_str());
            let why = format!("it is or holds '{shown}', which Deepwash never removes");
            return Some(explain(place, &why));
        }
        if let Some(other) = self.find_listed_inside(application, place) {
            let why = format!("'{}' is installed there", other.name);
            return Some(explain(place, &why));
        }
        let refusal = gate.check_that_nothing_kept_goes_with(&real).err();
        refusal.map(|refusal| explain(place, &refusal.to_string()))
    }

    fn find_what_it_is_around(&self, place: &Path) -> Option<PathBuf> {
        let spellings = self.disk.list_spellings_of_a_place(place);
        let mut spellings = spellings.iter();
        spellings.find_map(|place| self.protection.find_what_it_is_or_holds(place))
    }

    fn find_listed_inside(&self, own: &Application, place: &Path) -> Option<&Application> {
        let folder = self.disk.list_spellings_of_a_place(place);
        let below = self.list_applications_below(&folder);
        let mut inside = below.filter(|found| found.is_listed);
        let found = inside.find(|found| !is_the_same_product(own, found.application))?;
        Some(found.application)
    }
}

fn is_the_same_product(own: &Application, other: &Application) -> bool {
    own.place == other.place && own.name.eq_ignore_ascii_case(&other.name)
}

fn find_what_stays_of(leftovers: &Leftovers, gate: &Gate, walker: &Walker) -> Option<String> {
    let ask = |path: &Path, is_outside_the_home: bool| {
        let answer = if is_outside_the_home {
            gate.check_that_nothing_kept_goes_with(path)
        } else {
            gate.check_what_another_program_deletes(path, walker)
        };
        answer.err().map(|refusal| refusal.to_string())
    };
    let left_alone = leftovers.left_alone.iter();
    let mut staying = left_alone.filter(|place| place.goes.is_certain());
    let of_left_alone = staying.find_map(|place| {
        let why = place.must_stay.then(|| place.why.clone());
        let why = why.or_else(|| ask(&place.path, place.is_outside_the_home));
        Some(write_reason(&place.path, &why?))
    });
    of_left_alone.or_else(|| {
        let found = leftovers.found.iter();
        let mut going = found.filter(|found| found.goes.is_certain());
        going.find_map(|found| {
            let why = ask(&found.path, found.is_outside_the_home)?;
            Some(write_reason(&found.path, &why))
        })
    })
}

fn write_reason(path: &Path, why: &str) -> String {
    let shown = clean_text(path.as_os_str());
    format!("its uninstaller also deletes '{shown}', which must stay: {why}")
}

fn read_snap_name(identifier: &Identifier) -> Option<&str> {
    match identifier {
        Identifier::SnapName(name) if identifier.is_well_formed() => Some(name),
        _ => None,
    }
}

fn advise_about_a_snap(snap: &str) -> String {
    let what = if BROWSERS.contains(&snap) {
        "this data, the profile of the browser included,"
    } else {
        "this data"
    };
    format!(
        "To remove it all the same, type 'snap save {snap}' first: it keeps a copy, without what the snap leaves out and what is mounted there. Then 'snap remove {snap}' deletes {what} for every account"
    )
}
