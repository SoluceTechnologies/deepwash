use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

use crate::exec::owner::{NotOffered, OwnerFolders, OwnerTools};
use crate::model::{CancelToken, OwnerCommand, Target};
use crate::platform::resolve_path;
use crate::safety::System;

pub const AGREEING_SUDO: &str = "printf '%s\\n' \"$*\" >> sudo.log
[ \"$1\" = -v ] && exit 0
[ \"$2\" = -v ] && exit 0
shift 3
exec \"$@\"";
pub const REFUSING_SUDO: &str = "printf '%s\\n' \"$*\" >> sudo.log
echo 'sudo: a password is required' >&2
exit 1";

pub const OLD_PACKAGE: &str = "echo '==> Candidate packages:'
echo a-1-1-any.pkg.tar.zst
echo
echo '==> finished dry run: 1 candidates (disk space saved: 1 MiB)'";

pub struct MadeUpSystem {
    _sandbox: Option<TempDir>,
    pub root: PathBuf,
    pub home: PathBuf,
}

impl MadeUpSystem {
    pub fn new() -> Self {
        let sandbox = TempDir::new().unwrap();
        let outer = resolve_path(sandbox.path()).unwrap();
        let home = outer.join("home");
        fs::create_dir(&home).unwrap();
        Self {
            _sandbox: Some(sandbox),
            ..Self::at(&outer.join("system"), &home)
        }
    }

    pub fn at(root: &Path, home: &Path) -> Self {
        make_folder(root);
        Self {
            _sandbox: None,
            root: resolve_path(root).unwrap(),
            home: home.to_path_buf(),
        }
    }

    pub fn tools(&self) -> OwnerTools {
        OwnerTools::in_folder(&self.root)
    }

    pub fn add_rpm(&self, script: &str) {
        self.add_system_program("rpm", script);
        let packages = self.in_root("usr/lib/sysimage/rpm");
        make_folder(&packages);
        fs::write(packages.join("rpmdb.sqlite"), "").unwrap();
    }

    pub fn tools_of_root(&self) -> OwnerTools {
        let mut tools = self.tools();
        tools.is_administrator = true;
        tools
    }

    pub fn add_system_program(&self, name: &str, script: &str) -> PathBuf {
        self.add_program("usr/bin", name, script)
    }

    pub fn add_user_program(&self, name: &str, script: &str) -> PathBuf {
        self.add_program("user-bin", name, script)
    }

    pub fn add_program(&self, folder: &str, name: &str, script: &str) -> PathBuf {
        self.add_script(folder, name, &format!("#!/bin/sh\n{script}\n"))
    }

    pub fn add_script(&self, folder: &str, name: &str, script: &str) -> PathBuf {
        let program = self.root.join(folder).join(name);
        self.make_way(program.parent().unwrap());
        let text = program.with_extension("text");
        fs::write(&text, script).unwrap();
        for (tool, first) in [("/bin/cp", &text), ("/bin/chmod", &PathBuf::from("755"))] {
            let mut made = Command::new(tool);
            assert!(made.arg(first).arg(&program).status().unwrap().success());
        }
        program
    }

    pub fn make_way(&self, folder: &Path) {
        fs::create_dir_all(folder).unwrap();
        let way = folder.ancestors();
        for folder in
            way.take_while(|folder| *folder != self.root && folder.starts_with(&self.root))
        {
            make_folder(folder);
        }
    }

    pub fn fill(&self, place: &Path, bytes: usize) {
        fs::create_dir_all(place).unwrap();
        self.make_way(place);
        fs::write(place.join("package"), vec![1; bytes]).unwrap();
    }

    pub fn in_root(&self, below: &str) -> PathBuf {
        below
            .split('/')
            .fold(self.root.clone(), |folder, name| folder.join(name))
    }

    pub fn in_home(&self, below: &str) -> PathBuf {
        below
            .split('/')
            .fold(self.home.clone(), |folder, name| folder.join(name))
    }

    pub fn offer(&self, command: OwnerCommand) -> Result<Vec<Target>, NotOffered> {
        self.offer_with(&self.tools(), command)
    }

    pub fn offer_with(
        &self,
        tools: &OwnerTools,
        command: OwnerCommand,
    ) -> Result<Vec<Target>, NotOffered> {
        let folders = OwnerFolders {
            home: &self.home,
            local_data: &self.home.join("AppData").join("Local"),
            only_entry: None,
        };
        let offers = tools.offer(command, System::CURRENT, &folders, &CancelToken::new())?;
        Ok(offers.into_iter().map(|offer| offer.target).collect())
    }

    pub fn offer_only(&self, command: OwnerCommand) -> Target {
        let mut offers = self.offer(command).unwrap();
        assert_eq!(offers.len(), 1, "{offers:?}");
        offers.remove(0)
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.root.join(name)).unwrap_or_default()
    }
}

pub fn make_folder(folder: &Path) {
    fs::create_dir_all(folder).unwrap();
    fs::set_permissions(folder, Permissions::from_mode(0o755)).unwrap();
}

pub fn read_words(target: &Target) -> &[String] {
    target.find_command_line().unwrap()
}

pub fn plant_snap(system: &MadeUpSystem) -> PathBuf {
    let snap = system.in_root("var/lib/snapd/snaps/vlc_200.snap");
    fs::create_dir_all(snap.parent().unwrap()).unwrap();
    fs::write(&snap, vec![1; 20_000]).unwrap();
    snap
}

pub fn keep_in_the_cache_of_snap(system: &MadeUpSystem, snap: &Path) {
    let cache = system.in_root("var/lib/snapd/cache");
    fs::create_dir_all(&cache).unwrap();
    fs::hard_link(snap, cache.join("0123abcd")).unwrap();
}
