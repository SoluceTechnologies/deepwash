use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tempfile::TempDir;

use crate::config::{Config, Loaded};
use crate::model::{Item, Target, Tool};
use crate::platform::{Dirs, Mount, Mounts, resolve_path};
use crate::safety::environment::{AccountHomeLookup, Environment};
use crate::safety::protected::ProtectedPaths;
use crate::safety::system::System;
use crate::safety::unasked_mount::ServedMountsReader;
use crate::safety::{Gate, GateError, Guard};

mod items;

pub use items::{
    SHOWN_RUN, describe_command, describe_engine_object, describe_folder, with_method,
};

pub fn report_not_run(reason: &str) {
    let must_run = std::env::var_os("DEEPWASH_TEST_RUN_ALL").is_some();
    assert!(!must_run, "a test cannot run: {reason}");
    eprintln!("NOT RUN: {reason}");
}

pub struct AgreeingGuard;

impl Guard for AgreeingGuard {
    fn still_ok(&self, _item: &Item) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Default)]
pub struct GateOptions<'a> {
    pub keep: Vec<PathBuf>,
    pub mounted: Vec<PathBuf>,
    pub reads_real_mounts: bool,
    pub sandbox: Option<&'a OsStr>,
    pub account_home: Option<PathBuf>,
    pub variables: Vec<(&'static str, PathBuf)>,
    pub served: Option<ServedMountsReader>,
}

pub struct TemporaryHome {
    folder: TempDir,
    pub dirs: Dirs,
}

impl TemporaryHome {
    pub fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let home = resolve_path(folder.path()).unwrap().join("home");
        fs::create_dir(&home).unwrap();
        let dirs = Dirs {
            config: home.join("own/config/deepwash"),
            state: home.join("own/state/deepwash"),
            cache: home.join("own/cache/deepwash"),
            home,
        };
        Self { folder, dirs }
    }

    pub fn outer_folder(&self) -> &Path {
        self.folder.path()
    }

    pub fn path(&self, relative: &str) -> PathBuf {
        self.dirs.home.join(relative)
    }

    pub fn create_folder(&self, relative: &str) -> PathBuf {
        let folder = self.path(relative);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    pub fn create_file(&self, relative: &str) -> PathBuf {
        let file = self.path(relative);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "content").unwrap();
        file
    }

    pub fn create_large_file(&self, relative: &str) -> PathBuf {
        let file = self.create_file(relative);
        fs::write(&file, vec![1; 10_000]).unwrap();
        file
    }

    pub fn describe(&self, path: &Path) -> Item {
        describe_folder(path, &self.dirs.home)
    }

    pub fn build_unguarded_gate(&self, options: GateOptions) -> Result<Gate, GateError> {
        let account_home = options.account_home.clone();
        let account_home = account_home.unwrap_or_else(|| self.dirs.home.clone());
        self.build_gate_with_lookup(options, &|| Ok(Some(account_home.clone())))
    }

    pub fn build_gate_with_lookup(
        &self,
        options: GateOptions,
        find_account_home: AccountHomeLookup,
    ) -> Result<Gate, GateError> {
        build_gate_in(&self.dirs, options, find_account_home)
    }

    pub fn build_gate(&self, options: GateOptions) -> Gate {
        self.build_unguarded_gate(options)
            .unwrap_or_else(|error| panic!("{error}"))
            .with_guard(Tool::Purge, Arc::new(AgreeingGuard))
    }

    pub fn open_gate(&self) -> Gate {
        self.build_gate(GateOptions::default())
    }
}

pub fn build_gate_in(
    dirs: &Dirs,
    options: GateOptions,
    find_account_home: AccountHomeLookup,
) -> Result<Gate, GateError> {
    let loaded = Loaded {
        config: Config {
            keep: options.keep,
            ..Config::default()
        },
        ..Loaded::default()
    };
    let mounts = create_mount_table(&options.mounted);
    let find_variable = |wanted: &str| {
        let mut variables = options.variables.iter();
        let found = variables.find(|(name, _)| *name == wanted);
        found.map(|(_, value)| value.into())
    };
    let nothing_served: ServedMountsReader = Arc::new(|| Ok(Vec::new()));
    let environment = Environment {
        read_served_mounts: options.served.unwrap_or(nothing_served),
        sandbox: options.sandbox.map(OsStr::to_owned),
        find_account_home,
        variables: &find_variable,
        load_mounts: if options.reads_real_mounts {
            Box::new(|| Mounts::load().map(Arc::new))
        } else {
            Box::new(move || Ok(Arc::clone(&mounts)))
        },
    };
    Gate::build(dirs, &loaded, environment)
}

pub fn create_mount_table(mount_points: &[PathBuf]) -> Arc<Mounts> {
    let root = PathBuf::from(if cfg!(windows) { r"C:\" } else { "/" });
    let entries = [root].into_iter().chain(mount_points.iter().cloned());
    Arc::new(Mounts::from_entries(entries.map(Mount::on_a_local_disk).collect()).unwrap())
}

pub fn create_mount_table_with_servers(servers: &[PathBuf]) -> Arc<Mounts> {
    let root = PathBuf::from(if cfg!(windows) { r"C:\" } else { "/" });
    let servers = servers.iter().map(Mount::on_a_server);
    let mounts = [Mount::on_a_local_disk(root)].into_iter().chain(servers);
    Arc::new(Mounts::from_entries(mounts.collect()).unwrap())
}

pub fn read_cleared_path(gate: &Gate, item: &Item) -> PathBuf {
    let cleared = gate.check(item).unwrap_or_else(|refusal| {
        panic!("should be cleared: {refusal}");
    });
    match cleared.target() {
        Target::Path { path, .. } => path.clone(),
        Target::Docker { .. } | Target::Owner { .. } | Target::Report { .. } => {
            panic!("a path was expected")
        }
    }
}

pub fn link_to_folder(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(target, link).unwrap();
}

pub(in crate::safety) fn choose_home(system: System) -> &'static str {
    match system {
        System::Linux => "/home/me",
        System::MacOs => "/Users/me",
        System::Windows => r"C:\Users\me",
    }
}

pub(in crate::safety) fn locate_usual_dirs(system: System, home: &str) -> Dirs {
    let (config, state, cache) = match system {
        System::Linux => (".config", ".local/state", ".cache"),
        System::MacOs => (".config", "Library/Logs", "Library/Caches"),
        System::Windows => (
            r"AppData\Roaming",
            r"AppData\Local\state",
            r"AppData\Local\cache",
        ),
    };
    let locate = |folder: &str| PathBuf::from(format!("{home}/{folder}/deepwash"));
    Dirs {
        home: home.into(),
        config: locate(config),
        state: locate(state),
        cache: locate(cache),
    }
}

pub(in crate::safety) fn plan_protection(system: System, home: &str) -> ProtectedPaths {
    ProtectedPaths::plan(
        system,
        &locate_usual_dirs(system, home),
        Some(Path::new(home)),
        &|_| None,
    )
}
