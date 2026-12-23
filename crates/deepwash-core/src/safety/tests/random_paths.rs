use std::path::Path;

use super::fixtures::{choose_home, plan_protection};
use crate::safety::spelling::check_spelling;
use crate::safety::system::System;

const ROUNDS: usize = 20_000;

pub struct RandomNumbers(u64);

impl RandomNumbers {
    pub fn start_from(seed: u64) -> Self {
        Self(seed)
    }

    pub fn pick<'a, T>(&mut self, choices: &'a [T]) -> &'a T {
        &choices[self.draw_below(choices.len())]
    }

    pub fn draw_below(&mut self, limit: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % limit
    }
}

fn build_path(numbers: &mut RandomNumbers, system: System) -> String {
    let starts = match system {
        System::Linux => ["/", "/home/me/", "/run/", "/var/", ""],
        System::MacOs => ["/", "/Users/me/", "/System/Volumes/Data/", "/private/", ""],
        System::Windows => [
            r"C:\",
            r"c:/Users/ME/",
            r"\\?\C:\",
            r"\\server\share\",
            r"\",
        ],
    };
    let names = [
        "projects",
        "app",
        "target",
        "usr",
        "etc",
        "var",
        "Windows",
        "windows",
        "Program Files",
        "home",
        "Users",
        "me",
        "ME",
        ".ssh",
        ".SSH",
        ".aws",
        "..",
        ".",
        "",
        " ",
        "nul",
        "x.",
        "a:b",
        "Library",
        "Keychains",
        "media",
        "a\u{7}",
        ".config",
        "chromium",
        ".mozilla",
        "disk.vhdx",
    ];
    let separators: &[&str] = match system {
        System::Windows => &["\\", "/", "\\\\"],
        System::Linux | System::MacOs => &["/", "//"],
    };
    let mut path = numbers.pick(&starts).to_string();
    for _ in 0..numbers.draw_below(6) {
        path += *numbers.pick(&names);
        path += *numbers.pick(separators);
    }
    path
}

fn list_plain_names(system: System, path: &str) -> Vec<String> {
    let mut text = path.to_string();
    if system != System::Linux {
        text = text.to_lowercase();
    }
    if system == System::Windows {
        text = text.replace('\\', "/").replacen("//?/", "", 1);
    }
    text = text.replacen("/system/volumes/data", "", 1);
    text.split('/')
        .filter(|name| !name.is_empty() && *name != ".")
        .map(str::to_string)
        .collect()
}

fn list_forbidden_starts(system: System) -> &'static [&'static [&'static str]] {
    match system {
        System::Linux => &[
            &["usr"],
            &["etc"],
            &["var"],
            &["home", "me", ".mozilla"],
            &["home", "me", ".config", "chromium"],
        ],
        System::MacOs => &[
            &["usr"],
            &["etc"],
            &["var"],
            &["private", "var"],
            &["private", "etc"],
            &["system"],
            &["users", "me", "library", "keychains"],
        ],
        System::Windows => &[&["c:", "windows"], &["c:", "program files"]],
    }
}

#[test]
fn a_cleared_path_is_always_full_and_outside_protected_folders() {
    for system in [System::Linux, System::MacOs, System::Windows] {
        let protection = plan_protection(system, choose_home(system));
        let mut numbers = RandomNumbers::start_from(7);
        let mut cleared_paths = 0;
        for _ in 0..ROUNDS {
            let text = build_path(&mut numbers, system);
            let path = Path::new(&text);
            if check_spelling(system, path).is_err() || protection.check_path(path).is_err() {
                continue;
            }
            cleared_paths += 1;
            let names = list_plain_names(system, &text);
            let is_full = match system {
                System::Windows => text.get(1..2) == Some(":") || text.starts_with(r"\\"),
                System::Linux | System::MacOs => text.starts_with('/'),
            };
            assert!(is_full, "{system:?} {text:?}");
            assert!(!text.contains(char::is_control), "{system:?} {text:?}");
            for name in &names {
                let name = name.to_lowercase();
                let is_hostile = ["..", ".ssh", ".aws"].contains(&name.as_str());
                assert!(!is_hostile, "{system:?} {text:?}");
            }
            for start in list_forbidden_starts(system) {
                let is_inside = names.iter().take(start.len()).eq(start.iter());
                assert!(!is_inside, "{system:?} {text:?}");
            }
        }
        assert!(cleared_paths > ROUNDS / 50, "{system:?} {cleared_paths}");
    }
}
