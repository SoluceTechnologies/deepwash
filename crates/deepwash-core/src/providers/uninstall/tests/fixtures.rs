use std::path::PathBuf;
use std::sync::Arc;

use crate::applications::{Application, Identifier, Installed, Source, TraceKind};
use crate::platform::{Mount, Mounts};
use crate::providers::uninstall::search::Surroundings;
use crate::providers::uninstall::{LeftAlone, LeftoverKind, Leftovers, Search, SearchedElsewhere};
use crate::safety::System;
use crate::safety::tests::fixtures::{TemporaryHome, create_mount_table};

pub const LOCAL_DATA: &str = "AppData/Local";

pub struct TestHome {
    pub home: TemporaryHome,
    pub mounts: Arc<Mounts>,
}

impl TestHome {
    pub fn new() -> Self {
        Self {
            home: TemporaryHome::new(),
            mounts: create_mount_table(&[]),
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
            path: self.home.path(place),
            is_known_as_remote,
            is_automount: false,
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
        let elsewhere = SearchedElsewhere::default();
        self.find_with(system, application, installed, Some(&elsewhere))
    }

    pub fn find_with(
        &self,
        system: System,
        application: &Application,
        installed: &Installed,
        elsewhere: Option<&SearchedElsewhere>,
    ) -> Leftovers {
        let leftovers = match self.start_search(system, installed, elsewhere) {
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
        elsewhere: Option<&'a SearchedElsewhere>,
    ) -> Result<Search<'a>, LeftAlone> {
        let surroundings = Surroundings {
            system,
            dirs: &self.home.dirs,
            mounts: Mounts::clone(&self.mounts),
            find_variable: &|name| {
                (name == "LOCALAPPDATA").then(|| self.home.path(LOCAL_DATA).into())
            },
        };
        Search::build(surroundings, installed, elsewhere)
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
