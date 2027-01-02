use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub struct Expected {
    pub rule: &'static str,
    pub program: &'static str,
    arguments: &'static [&'static str],
    place: &'static str,
}

pub const EXPECTED: [Expected; 9] = [
    Expected {
        rule: "apt-clean",
        program: "apt-get",
        arguments: &[
            "-o",
            "Dir::Cache::Archives=/var/cache/apt/archives",
            "clean",
        ],
        place: "/var/cache/apt/archives",
    },
    Expected {
        rule: "dnf-clean",
        program: "dnf5",
        arguments: &["clean", "all"],
        place: "/var/cache/libdnf5",
    },
    Expected {
        rule: "zypper-clean",
        program: "zypper",
        arguments: &[
            "--non-interactive",
            "--pkg-cache-dir",
            "/var/cache/zypp/packages",
            "clean",
        ],
        place: "/var/cache/zypp/packages",
    },
    Expected {
        rule: "pacman-cache",
        program: "paccache",
        arguments: &[
            "--remove",
            "--nocolor",
            "--cachedir",
            "/var/cache/pacman/pkg",
        ],
        place: "/var/cache/pacman/pkg",
    },
    Expected {
        rule: "apk-cache-clean",
        program: "apk",
        arguments: &["cache", "clean"],
        place: "/var/cache/apk",
    },
    Expected {
        rule: "uv-cache-clean",
        program: "uv",
        arguments: &["cache", "clean", "--cache-dir", "~/.cache/uv"],
        place: "~/.cache/uv",
    },
    Expected {
        rule: "pnpm-store-prune",
        program: "pnpm",
        arguments: &[
            "--config.store-dir=~/.local/share/pnpm/store",
            "store",
            "prune",
        ],
        place: "~/.local/share/pnpm/store",
    },
    Expected {
        rule: "brew-cleanup",
        program: "brew",
        arguments: &["cleanup"],
        place: "~/Library/Caches/Homebrew",
    },
    Expected {
        rule: "component-store",
        program: "Dism.exe",
        arguments: &["/Online", "/Cleanup-Image", "/StartComponentCleanup"],
        place: r"C:\Windows\WinSxS",
    },
];

impl Expected {
    pub fn is_program(&self, word: &str) -> bool {
        Path::new(word)
            .file_name()
            .is_some_and(|name| name == self.program)
    }

    pub fn list_arguments(&self) -> Vec<String> {
        let arguments = self.arguments.iter();
        arguments.map(|argument| fill_home(argument)).collect()
    }

    pub fn locate(&self) -> PathBuf {
        PathBuf::from(fill_home(self.place))
    }
}

fn fill_home(text: &str) -> String {
    if !text.contains('~') {
        return text.into();
    }
    let home = fs::canonicalize(env::var_os("HOME").unwrap()).unwrap();
    text.replace('~', home.to_str().unwrap())
}
