use std::path::PathBuf;
use std::sync::Arc;

use crate::applications::{Application, Identifier, Installed, Source, TraceKind};
use crate::platform::{Mount, Mounts};
use crate::providers::uninstall::search::Surroundings;
use crate::providers::uninstall::{LeftAlone, LeftoverKind, Leftovers, Search};
use crate::safety::tests::fixtures::{TemporaryHome, create_mount_table};
use crate::safety::{Reach, System};

pub const COMPUTER: &str = "computer";
pub const LOCAL_DATA: &str = "AppData/Local";

pub struct TestHome {
    pub home: TemporaryHome,
    pub mounts: Arc<Mounts>,
    pub local_data: Option<PathBuf>,
    pub has_full_disk_access: bool,
}

impl TestHome {
    pub fn new() -> Self {
        let home = TemporaryHome::new();
        Self {
            local_data: Some(home.path(LOCAL_DATA)),
            home,
            mounts: create_mount_table(&[]),
            has_full_disk_access: true,
        }
    }

    pub fn with(files: &[&str]) -> Self {
        let test_home = Self::new();
        for file in files {
            test_home.home.create_file(file);
        }
        test_home
    }

    pub fn mount(&mut self, place: &str, is_known_as_remote: bool) {
        let root = PathBuf::from(if cfg!(windows) { r"C:\" } else { "/" });
        let mount = Mount {
            is_known_as_remote,
            ..Mount::on_a_local_disk(self.home.path(place))
        };
        let mounts = Mounts::from_entries(vec![Mount::on_a_local_disk(root), mount]);
        self.mounts = Arc::new(mounts.unwrap());
    }

    pub fn find(
        &self,
        system: System,
        application: &Application,
        installed: &Installed,
    ) -> Leftovers {
        let leftovers = match self.start_search(system, installed) {
            Ok(search) => search.find_left_by(application),
            Err(problem) => Leftovers {
                left_alone: vec![problem],
                ..Leftovers::default()
            },
        };
        for offered in &leftovers.found {
            let mut left_alone = leftovers.left_alone.iter();
            assert!(!left_alone.any(|place| place.path == offered.path));
        }
        leftovers
    }

    pub fn start_search<'a>(
        &self,
        system: System,
        installed: &'a Installed,
    ) -> Result<Search<'a>, LeftAlone> {
        let surroundings = Surroundings {
            system,
            reach: Reach::everywhere_from(&self.home.path(COMPUTER)),
            dirs: &self.home.dirs,
            mounts: Mounts::clone(&self.mounts),
            find_variable: &|name| {
                let local_data = self.local_data.clone().filter(|_| name == "LOCALAPPDATA");
                local_data.map(Into::into)
            },
            has_full_disk_access: self.has_full_disk_access,
        };
        Search::build(surroundings, installed)
    }

    pub fn list(
        &self,
        system: System,
        application: &Application,
        installed: &Installed,
    ) -> Vec<(String, LeftoverKind)> {
        let leftovers = self.find(system, application, installed);
        self.shorten_all(&leftovers)
    }

    pub fn shorten_all(&self, leftovers: &Leftovers) -> Vec<(String, LeftoverKind)> {
        let found = leftovers.found.iter();
        found
            .map(|leftover| (self.shorten(&leftover.path), leftover.kind))
            .collect()
    }

    pub fn shorten(&self, path: &std::path::Path) -> String {
        let below = path.strip_prefix(&self.home.dirs.home).unwrap();
        below.to_str().unwrap().replace('\\', "/")
    }

    pub fn read_reasons(&self, leftovers: &Leftovers) -> Vec<(String, String)> {
        let places = leftovers.left_alone.iter();
        places
            .map(|place| (self.shorten(&place.path), place.why.clone()))
            .collect()
    }
}

pub fn make_bundle(name: &str, identifier: &str) -> Application {
    Application {
        identifiers: vec![Identifier::BundleId(identifier.into())],
        place: Some(format!("/Applications/{name}.app").into()),
        ..Application::new(Source::Bundle, name.into())
    }
}

pub fn make_bundle_inside(holder: &Application, name: &str, identifier: &str) -> Application {
    Application {
        place: holder.place.clone(),
        ..make_bundle(name, identifier)
    }
}

pub fn make_flatpak(user: bool, identifier: &str) -> Application {
    Application {
        identifiers: vec![
            Identifier::FlatpakId(identifier.into()),
            Identifier::Package(format!("{identifier}/x86_64/stable")),
        ],
        ..Application::new(Source::Flatpak { user }, identifier.into())
    }
}

pub fn make_snap(name: &str) -> Application {
    Application {
        identifiers: vec![Identifier::SnapName(name.into())],
        ..Application::new(Source::Snap, name.into())
    }
}

pub fn make_store_application(family: &str) -> Application {
    Application {
        identifiers: vec![Identifier::StoreFamily(family.into())],
        place: Some(format!("C:/Program Files/WindowsApps/{family}").into()),
        ..Application::new(Source::Store, family.into())
    }
}

pub fn list_one(application: &Application) -> Installed {
    list_all(std::slice::from_ref(application))
}

pub fn list_all(applications: &[Application]) -> Installed {
    Installed {
        applications: applications.to_vec(),
        readable_traces: [
            TraceKind::BundleIdentifier,
            TraceKind::FlatpakData,
            TraceKind::SnapData,
            TraceKind::StoreData,
        ]
        .into(),
        ..Installed::default()
    }
}
