use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::exec::{OwnerTools, PolicyChange, TouchIdError, change_touch_id, plan_touch_id};
use crate::platform::{Dirs, resolve_path};
use crate::test_dirs::make_dirs;

pub const SUDO: &str = "printf '%s\\n' \"$*\" >> sudo.log
[ -e sudo.broken ] && { echo 'sudo: unable to initialize PAM' >&2; exit 1; }
[ \"$2\" = -v ] && exit 0
shift 2
exec \"$@\"";
pub const INSTALL: &str = "[ \"$*\" = \"-S -o root -g wheel -m 0444 $8 $9\" ] || exit 64
/bin/rm -f \"$9\" && /bin/cp \"$8\" \"$9\" && /bin/chmod 0444 \"$9\"";
pub const MOVE: &str = "exec /bin/mv \"$@\"";
const REMOVE: &str = "exec /bin/rm \"$@\"";
const POLICY_OF_SUDO: &str = "auth include sudo_local\nauth required pam_opendirectory.so\n";
const TEMPLATE: &str = "# for Touch ID\n#auth       sufficient     pam_tid.so\n";

pub struct Mac {
    _sandbox: TempDir,
    pub root: PathBuf,
    pub dirs: Dirs,
}

impl Mac {
    pub fn new() -> Self {
        let sandbox = TempDir::new().unwrap();
        let outer = resolve_path(sandbox.path()).unwrap();
        let mac = Self {
            root: outer.join("system"),
            dirs: make_dirs(&outer),
            _sandbox: sandbox,
        };
        for folder in ["", "usr", "usr/bin", "etc", "etc/pam.d"] {
            let folder = mac.root.join(folder);
            fs::create_dir(&folder).unwrap();
            fs::set_permissions(&folder, Permissions::from_mode(0o755)).unwrap();
        }
        for (name, script) in [
            ("sudo", SUDO),
            ("install", INSTALL),
            ("mv", MOVE),
            ("rm", REMOVE),
        ] {
            mac.add_program(name, script);
        }
        mac.write("sudo", POLICY_OF_SUDO);
        mac.write("sudo_local.template", TEMPLATE);
        mac
    }

    pub fn add_program(&self, name: &str, script: &str) {
        let program = self.root.join("usr/bin").join(name);
        fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&program, Permissions::from_mode(0o755)).unwrap();
    }

    pub fn locate(&self, name: &str) -> PathBuf {
        self.root.join("etc/pam.d").join(name)
    }

    pub fn write(&self, name: &str, text: &str) {
        let file = self.locate(name);
        let _ = fs::remove_file(&file);
        fs::write(&file, text).unwrap();
        fs::set_permissions(&file, Permissions::from_mode(0o444)).unwrap();
    }

    pub fn read(&self) -> Option<String> {
        fs::read_to_string(self.locate("sudo_local")).ok()
    }

    pub fn tools(&self) -> OwnerTools {
        OwnerTools::in_folder(&self.root)
    }

    pub fn plan(&self, must_be_on: bool) -> Result<Option<PolicyChange>, TouchIdError> {
        plan_touch_id(&self.tools(), &self.dirs, must_be_on)
    }

    pub fn switch(&self, must_be_on: bool) -> Result<(), TouchIdError> {
        match self.plan(must_be_on)? {
            Some(change) => change_touch_id(&self.tools(), &self.dirs, &change),
            None => Ok(()),
        }
    }

    pub fn list_policies(&self) -> Vec<String> {
        list_names(&self.root.join("etc/pam.d"))
    }

    pub fn has_asked_sudo(&self) -> bool {
        self.root.join("sudo.log").exists()
    }
}

pub fn list_names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).into_iter().flatten();
    let names = entries.map(|entry| entry.unwrap().file_name());
    let mut names: Vec<String> = names
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}
