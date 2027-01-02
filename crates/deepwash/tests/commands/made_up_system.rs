use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use crate::support::{MadeUpHome, create_file};

pub const PASSWORD: &str = "open";
pub const QUESTION_OF_SUDO: &str = "Made-up password:";
const LONGEST_WAIT: Duration = Duration::from_secs(120);
const SUDO: &str = "if [ \"$1\" = -v ]; then
    /usr/bin/env > \"$SYSTEM/variables-of-the-question\"
    printf 'Made-up password: ' > /dev/tty
    read -r answer < /dev/tty
    [ \"$answer\" = open ] || exit 1
    : > \"$SYSTEM/granted\"
    exit 0
fi
if [ ! -e \"$SYSTEM/granted\" ]; then
    echo 'sudo: a password is required' >&2
    exit 1
fi
[ \"$2\" = -v ] && exit 0
echo \"$*\" > \"$SYSTEM/sudo.log\"
/usr/bin/env > \"$SYSTEM/variables\"
shift 3
exec \"$@\"";
const APT: &str = "echo ran > \"$SYSTEM/apt.log\"; /bin/rm \"${2#*=}/package.deb\"";
pub const LASTING: &str = "echo started > \"$SYSTEM/started\"
i=0
while [ ! -e \"$SYSTEM/go-on\" ] && [ $i -lt 6000 ]; do i=$((i+1)); /bin/sleep 0.02; done
echo more
echo more >&2
echo finished > \"$SYSTEM/finished\"";
const NIX: &str = "echo ran > \"$SYSTEM/nix.log\"; /bin/rm \"$SYSTEM/nix/store/dead\"";

pub struct MadeUpSystem {
    pub home: MadeUpHome,
    pub root: PathBuf,
}

impl MadeUpSystem {
    pub fn new() -> Self {
        let home = MadeUpHome::new();
        let root = home.sandbox.join("system");
        for folder in ["", "usr", "usr/bin", "user-bin"] {
            let folder = root.join(folder);
            fs::create_dir_all(&folder).unwrap();
            fs::set_permissions(&folder, Permissions::from_mode(0o755)).unwrap();
        }
        let system = Self { home, root };
        system.add_program("usr/bin/sudo", SUDO);
        system.add_program("usr/bin/apt-get", APT);
        create_file(&system.package(), 30, 50_000);
        system.close_the_way_to(&system.package());
        system
    }

    fn close_the_way_to(&self, file: &Path) {
        let way = file.ancestors().skip(1);
        for folder in way.take_while(|folder| *folder != self.root) {
            fs::set_permissions(folder, Permissions::from_mode(0o755)).unwrap();
        }
    }

    pub fn add_nix(&self) -> PathBuf {
        self.add_program("user-bin/nix-collect-garbage", NIX);
        let dead = self.root.join("nix/store/dead");
        create_file(&dead, 30, 40_000);
        dead
    }

    pub fn package(&self) -> PathBuf {
        self.root.join("var/cache/apt/archives/package.deb")
    }

    pub fn add_program(&self, place: &str, script: &str) {
        let program = self.root.join(place);
        let system = self.root.display();
        fs::write(
            &program,
            format!("#!/bin/sh\nSYSTEM='{system}'\n{script}\n"),
        )
        .unwrap();
        fs::set_permissions(&program, Permissions::from_mode(0o755)).unwrap();
    }

    pub fn add_lasting_nix(&self) {
        self.add_nix();
        self.add_program("user-bin/nix-collect-garbage", LASTING);
    }

    pub fn wait_until_it_has(&self, name: &str) {
        let started = Instant::now();
        while !self.has(name) {
            assert!(started.elapsed() < LONGEST_WAIT, "no {name}");
            thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn let_it_finish(&self) {
        assert!(!self.has("finished"));
        fs::write(self.root.join("go-on"), "").unwrap();
        self.wait_until_it_has("finished");
    }

    pub fn has(&self, name: &str) -> bool {
        self.root.join(name).exists()
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.root.join(name)).unwrap_or_default()
    }

    pub fn write_root(&self) -> &str {
        write(&self.root)
    }
}

pub fn write(path: &Path) -> &str {
    path.to_str().unwrap()
}
