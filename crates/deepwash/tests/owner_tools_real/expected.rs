use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const REVISION: &str = "{revision}";

pub struct Expected {
    pub rule: &'static str,
    pub program: &'static str,
    arguments: &'static [&'static str],
    place: &'static str,
    watched: Option<&'static str>,
}

pub const EXPECTED: [Expected; 14] = [
    Expected {
        rule: "apt-clean",
        program: "apt-get",
        arguments: &[
            "-o",
            "Dir::Cache::Archives=/var/cache/apt/archives",
            "clean",
        ],
        place: "/var/cache/apt/archives",
        watched: None,
    },
    Expected {
        rule: "dnf-clean",
        program: "dnf5",
        arguments: &[
            "--setopt=system_cachedir=/var/cache/libdnf5",
            "clean",
            "all",
        ],
        place: "/var/cache/libdnf5",
        watched: None,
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
        watched: None,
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
        watched: None,
    },
    Expected {
        rule: "apk-cache-clean",
        program: "apk",
        arguments: &["--cache-dir", "/var/cache/apk", "cache", "clean"],
        place: "/var/cache/apk",
        watched: None,
    },
    Expected {
        rule: "journal-vacuum",
        program: "journalctl",
        arguments: &["--vacuum-time=14days"],
        place: "/var/log/journal",
        watched: None,
    },
    Expected {
        rule: "snap-old-revisions",
        program: "snap",
        arguments: &["remove", "--revision={revision}", "core22"],
        place: "/var/lib/snapd/snaps/core22_{revision}.snap",
        watched: Some("/var/lib/snapd/snaps"),
    },
    Expected {
        rule: "flatpak-unused-user",
        program: "flatpak",
        arguments: &["uninstall", "--unused", "--noninteractive", "--user"],
        place: "~/.local/share/flatpak",
        watched: None,
    },
    Expected {
        rule: "nix-garbage",
        program: "nix-collect-garbage",
        arguments: &[],
        place: "/nix/store",
        watched: None,
    },
    Expected {
        rule: "uv-cache-clean",
        program: "uv",
        arguments: &["cache", "clean", "--cache-dir", "~/.cache/uv"],
        place: "~/.cache/uv",
        watched: None,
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
        watched: None,
    },
    Expected {
        rule: "component-store",
        program: "Dism.exe",
        arguments: &["/Online", "/Cleanup-Image", "/StartComponentCleanup"],
        place: r"C:\Windows\WinSxS",
        watched: None,
    },
    Expected {
        rule: "system-caches",
        program: "deepwash",
        arguments: &["elevated", "system-caches", "--expect", "{revision}"],
        place: "/Library/Caches/com.example.deepwash-throwaway",
        watched: None,
    },
    Expected {
        rule: "windows-temp",
        program: "",
        arguments: &[],
        place: r"C:\Windows\Temp\deepwash-throwaway.log",
        watched: None,
    },
];
const RULES_OF_ONE_ENTRY: [&str; 2] = ["system-caches", "windows-temp"];

impl Expected {
    pub fn write_start_of_id(&self) -> String {
        let start = format!("owner:{}", self.rule);
        if !RULES_OF_ONE_ENTRY.contains(&self.rule) {
            return start;
        }
        let name = self.place.rsplit(['/', '\\']).next().unwrap();
        format!("{start}:{name}:")
    }

    pub fn is_program(&self, word: &str) -> bool {
        let name = Path::new(word).file_name();
        !word.contains('=') && name.is_some_and(|name| name == self.program)
    }

    pub fn list_arguments(&self, revision: &str) -> Vec<String> {
        let arguments = self.arguments.iter();
        arguments
            .map(|argument| fill_home(&argument.replace(REVISION, revision)))
            .collect()
    }

    pub fn locate(&self, revision: &str) -> PathBuf {
        PathBuf::from(fill_home(&self.place.replace(REVISION, revision)))
    }

    pub fn locate_what_is_watched(&self) -> PathBuf {
        PathBuf::from(fill_home(self.watched.unwrap_or(self.place)))
    }
}

pub fn fill_home(text: &str) -> String {
    if !text.contains('~') {
        return text.into();
    }
    let home = fs::canonicalize(env::var_os("HOME").unwrap()).unwrap();
    text.replace('~', home.to_str().unwrap())
}
