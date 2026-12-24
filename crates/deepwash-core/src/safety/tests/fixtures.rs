use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use tempfile::TempDir;

use crate::config::{Config, Loaded};
use crate::model::{
    ContainerConsent, DockerKind, InUse, Item, LastRun, Method, Risk, Size, State, Target, Tool,
};
use crate::platform::{Dirs, Mount, Mounts, metadata, resolve_path};
use crate::safety::environment::{AccountHomeLookup, Environment};
use crate::safety::protected::ProtectedPaths;
use crate::safety::system::System;
use crate::safety::{Gate, GateError, Guard};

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
        let loaded = Loaded {
            config: Config {
                keep: options.keep,
                ..Config::default()
            },
            ..Loaded::default()
        };
        let mounts = create_mount_table(&options.mounted);
        let environment = Environment {
            sandbox: options.sandbox.map(OsStr::to_owned),
            find_account_home,
            variables: &|_| None,
            load_mounts: if options.reads_real_mounts {
                Box::new(|| Mounts::load().map(Arc::new))
            } else {
                Box::new(move || Ok(Arc::clone(&mounts)))
            },
        };
        Gate::build(&self.dirs, &loaded, environment)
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

pub fn create_mount_table(mount_points: &[PathBuf]) -> Arc<Mounts> {
    let root = PathBuf::from(if cfg!(windows) { r"C:\" } else { "/" });
    let entries = [root]
        .iter()
        .chain(mount_points)
        .map(|path| Mount {
            path: path.clone(),
            is_remote: false,
        })
        .collect();
    Arc::new(Mounts::from_entries(entries).unwrap())
}

pub fn describe_folder(path: &Path, root: &Path) -> Item {
    let target = Target::Path {
        path: path.to_path_buf(),
        root: root.to_path_buf(),
        identity: metadata(path).unwrap().identity,
        method: Method::Delete,
    };
    make_item(Tool::Purge, target)
}

pub const SHOWN_RUN: LastRun = LastRun::Ended {
    started: Some(UNIX_EPOCH),
    finished: Some(UNIX_EPOCH),
};

pub fn describe_engine_object(kind: DockerKind) -> Item {
    let target = Target::Docker {
        engine: "local".into(),
        kind,
        id: "sha256:abc".into(),
        refs: ["app:latest".into()].into(),
        created: None,
        cache_limit: None,
        consent: (kind == DockerKind::Container)
            .then_some(ContainerConsent::OnlyStopped(SHOWN_RUN)),
        used_elsewhere: InUse::No,
    };
    make_item(Tool::Docker, target)
}

fn make_item(tool: Tool, target: Target) -> Item {
    Item {
        id: "item".into(),
        tool,
        group: "group".into(),
        label: "label".into(),
        details: Vec::new(),
        target,
        size: Size::Exact(1),
        risk: Risk::Safe,
        preselected: true,
        state: State::Available,
        last_used: None,
        blocked_by: Vec::new(),
    }
}

pub fn with_method(item: Item, wanted: Method) -> Item {
    let Target::Path {
        path,
        root,
        identity,
        ..
    } = item.target
    else {
        panic!("only a path has a method");
    };
    Item {
        target: Target::Path {
            path,
            root,
            identity,
            method: wanted,
        },
        ..item
    }
}

pub fn read_cleared_path(gate: &Gate, item: &Item) -> PathBuf {
    let cleared = gate.check(item).unwrap_or_else(|refusal| {
        panic!("should be cleared: {refusal}");
    });
    match cleared.target() {
        Target::Path { path, .. } => path.clone(),
        Target::Docker { .. } => panic!("a path was expected"),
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
