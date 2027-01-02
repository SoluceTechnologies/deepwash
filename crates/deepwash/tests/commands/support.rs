use std::env;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process;
use std::time::{Duration, SystemTime};

use assert_cmd::Command;
use deepwash_core::platform::Dirs;
use serde_json::Value;
use tempfile::TempDir;

pub const PROGRAM: &str = env!("CARGO_BIN_EXE_deepwash");
pub const SANDBOX: &str = "DEEPWASH_SANDBOX";
pub const VARIABLES_THAT_A_PROGRAM_NEEDS: [&str; 13] = [
    "PATH",
    "TMPDIR",
    "TEMP",
    "TMP",
    "SystemRoot",
    "SystemDrive",
    "windir",
    "ComSpec",
    "PATHEXT",
    "ProgramData",
    "ProgramFiles",
    "NUMBER_OF_PROCESSORS",
    "DEEPWASH_TEST_RUN_ALL",
];
pub const NOTHING_REMOVED: &str = "Nothing was removed. Use --apply to remove.";
pub const TAKES_NEW_INSTALLERS: &str = "DEEPWASH_TEST_NEW_INSTALLERS";
pub const NO_ENGINE: &str = "tcp://a-test-forgot-its-engine.invalid:1";
pub const FILE_BEHIND_FULL_DISK_ACCESS: [&str; 4] =
    ["Library", "Application Support", "com.apple.TCC", "TCC.db"];
const ONE_DAY: Duration = Duration::from_secs(24 * 60 * 60);
const OLD: u32 = 30;

#[derive(Debug)]
pub struct Ran {
    pub code: i32,
    pub results: String,
    pub messages: String,
}

pub struct MadeUpHome {
    _folder: TempDir,
    pub sandbox: PathBuf,
    pub home: PathBuf,
}

impl MadeUpHome {
    pub fn new() -> Self {
        let folder = TempDir::new_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let sandbox = folder.path().to_path_buf();
        let home = sandbox.join("Zoé Martin");
        fs::create_dir(&home).unwrap();
        let home = Self {
            _folder: folder,
            sandbox,
            home,
        };
        if cfg!(target_os = "macos") {
            create_file(&home.locate(&FILE_BEHIND_FULL_DISK_ACCESS), OLD, 1);
        }
        home
    }

    pub fn locate(&self, names: &[&str]) -> PathBuf {
        let mut path = self.home.clone();
        path.extend(names);
        path
    }

    pub fn create_project(&self, name: impl AsRef<OsStr>) -> PathBuf {
        self.create_project_of(name, OLD, 100)
    }

    pub fn create_project_of(&self, name: impl AsRef<OsStr>, days: u32, bytes: usize) -> PathBuf {
        let project = self.home.join("Projects").join(name.as_ref());
        create_file(&project.join("Cargo.toml"), OLD, 10);
        create_file(&project.join("src").join("main.rs"), OLD, 10);
        let target = project.join("target");
        create_file(&target.join("debug").join("app"), days, bytes);
        target
    }

    pub fn locate_cache_folder(&self) -> PathBuf {
        if cfg!(windows) {
            self.locate(&[".own", "local"])
        } else if cfg!(target_os = "macos") {
            self.locate(&["Library", "Caches"])
        } else {
            self.locate(&[".own", "cache"])
        }
    }

    pub fn create_cache(&self) -> PathBuf {
        let name = if cfg!(windows) { "pnpm-cache" } else { "pnpm" };
        let cache = self.locate_cache_folder().join(name);
        create_file(&cache.join("metadata").join("entry"), OLD, 50_000);
        cache
    }

    pub fn create_costly_cache(&self) -> PathBuf {
        let folder = self.locate_cache_folder().join("Cypress");
        let cache = if cfg!(windows) {
            folder.join("Cache")
        } else {
            folder
        };
        create_file(&cache.join("15.0.0").join("program"), OLD, 90_000);
        cache
    }

    pub fn create_refused_project(&self, name: &str) -> PathBuf {
        let target = self.create_project(name);
        fs::create_dir(target.join(".git")).unwrap();
        target
    }

    pub fn locate_dirs(&self) -> Dirs {
        let own = |folder: &[&str]| self.locate(folder).join("deepwash");
        let (config, state, cache) = if cfg!(windows) {
            let local = own(&[".own", "local"]);
            (
                own(&[".own", "config"]),
                local.join("log"),
                local.join("cache"),
            )
        } else if cfg!(target_os = "macos") {
            let logs = own(&["Library", "Logs"]);
            (own(&[".config"]), logs, own(&["Library", "Caches"]))
        } else {
            let state = own(&[".own", "state"]);
            (own(&[".own", "config"]), state, own(&[".own", "cache"]))
        };
        Dirs {
            home: self.home.clone(),
            config,
            state,
            cache,
        }
    }

    pub fn write_config(&self, text: &str) {
        let folder = self.locate_dirs().config;
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("config.toml"), text).unwrap();
    }

    pub fn list_variables(&self) -> [(&'static str, PathBuf); 18] {
        [
            (SANDBOX, self.sandbox.clone()),
            ("HOME", self.home.clone()),
            ("USERPROFILE", self.home.clone()),
            ("APPDATA", self.locate(&[".own", "config"])),
            ("LOCALAPPDATA", self.locate(&[".own", "local"])),
            ("XDG_CONFIG_HOME", self.locate(&[".own", "config"])),
            ("XDG_STATE_HOME", self.locate(&[".own", "state"])),
            ("XDG_CACHE_HOME", self.locate(&[".own", "cache"])),
            ("XDG_DATA_HOME", self.locate(&[".own", "data"])),
            ("DEEPWASH_NO_USUAL_ENGINES", "1".into()),
            ("DEEPWASH_NO_OWNER_PROGRAMS", "1".into()),
            (TAKES_NEW_INSTALLERS, "1".into()),
            ("DOCKER_HOST", NO_ENGINE.into()),
            ("DOCKER_CONFIG", self.locate(&[".own", "docker"])),
            ("DOCKER_CONTEXT", PathBuf::new()),
            ("DOCKER_CERT_PATH", PathBuf::new()),
            ("DOCKER_TLS", PathBuf::new()),
            ("DOCKER_TLS_VERIFY", PathBuf::new()),
        ]
    }

    pub fn isolate(&self, mut command: process::Command) -> process::Command {
        let needed = VARIABLES_THAT_A_PROGRAM_NEEDS.into_iter();
        let needed = needed.filter_map(|name| Some((name, env::var_os(name)?)));
        command.env_clear().envs(needed).envs(self.list_variables());
        command
    }

    pub fn isolate_for_an_engine(&self, command: process::Command) -> process::Command {
        let mut command = self.isolate(command);
        command.env_remove(SANDBOX);
        command
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "the tests start the program that they check"
    )]
    pub fn command(&self) -> Command {
        Command::from_std(self.isolate(process::Command::new(PROGRAM)))
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "the tests start the program that they check"
    )]
    pub fn command_for_an_engine(&self) -> Command {
        Command::from_std(self.isolate_for_an_engine(process::Command::new(PROGRAM)))
    }

    pub fn run<Argument: AsRef<OsStr>>(&self, arguments: &[Argument]) -> Ran {
        let output = self.command().args(arguments).output().unwrap();
        Ran {
            code: output.status.code().unwrap(),
            results: String::from_utf8(output.stdout).unwrap(),
            messages: String::from_utf8(output.stderr).unwrap(),
        }
    }

    pub fn run_json<Argument: AsRef<OsStr>>(&self, arguments: &[Argument]) -> (i32, Value) {
        let output = self.command().args(arguments).arg("--json").output();
        let output = output.unwrap();
        let document = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
            panic!("{error}: {}", String::from_utf8_lossy(&output.stdout));
        });
        (output.status.code().unwrap(), document)
    }

    pub fn identify(&self, target: &Path) -> String {
        self.identify_with("purge", target)
    }

    pub fn identify_with(&self, command: &str, target: &Path) -> String {
        let (_, document) = self.run_json(&[command]);
        let lists = [&document["items"], &document["skipped"]];
        let mut entries = lists.iter().flat_map(|list| list.as_array().unwrap());
        let wanted = fs::canonicalize(target).unwrap();
        let entry = entries.find(|entry| {
            let path = Path::new(entry["path"].as_str().unwrap());
            fs::canonicalize(path).unwrap() == wanted
        });
        entry.unwrap()["id"].as_str().unwrap().to_string()
    }
}

pub fn create_file(file: &Path, days: u32, bytes: usize) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, vec![1; bytes]).unwrap();
    let opened = File::options().write(true).open(file).unwrap();
    opened
        .set_modified(SystemTime::now() - ONE_DAY * days)
        .unwrap();
}

pub fn is_there(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

#[cfg(unix)]
pub fn report_not_run(reason: &str) {
    let must_run = env::var_os("DEEPWASH_TEST_RUN_ALL").is_some();
    assert!(!must_run, "a test cannot run: {reason}");
    eprintln!("NOT RUN: {reason}");
}
