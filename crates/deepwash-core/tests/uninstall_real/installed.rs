use std::collections::BTreeSet;
use std::process::Command;

const REFERENCE: &str = "/";

pub struct PackageManager {
    packages: &'static [&'static str],
    has_a_title: bool,
    marks: &'static [&'static str],
}

const RPM: PackageManager = PackageManager {
    packages: &[
        "rpm",
        "--query",
        "--all",
        "--queryformat",
        r"%{NAME}.%{ARCH}\n",
    ],
    has_a_title: false,
    marks: &[],
};

impl PackageManager {
    pub fn of(application: &str) -> Self {
        let source = application.split(':').nth(1).unwrap_or_default();
        match source {
            "apt" => Self {
                packages: &[
                    "dpkg-query",
                    "--show",
                    r"--showformat=${binary:Package} ${db:Status-Status}\n",
                ],
                has_a_title: false,
                marks: &["apt-mark", "showauto"],
            },
            "dnf" | "zypper" => RPM,
            "pacman" => Self {
                packages: &["pacman", "--query", "--quiet"],
                ..RPM
            },
            "snap" => Self {
                packages: &["snap", "list", "--color=never", "--unicode=never"],
                has_a_title: true,
                marks: &[],
            },
            "flatpak-user" => Self {
                packages: &["flatpak", "list", "--user", "--app", "--columns=ref"],
                ..RPM
            },
            _ => panic!("nobody knows what installed '{application}'"),
        }
    }

    pub fn list_packages(&self) -> BTreeSet<String> {
        let answer = ask(self.packages);
        let lines = answer.lines().skip(usize::from(self.has_a_title));
        let here = lines.filter(|line| !line.ends_with(" config-files"));
        here.filter_map(|line| line.split_whitespace().next())
            .map(str::to_string)
            .collect()
    }

    pub fn list_marks(&self) -> BTreeSet<String> {
        if self.marks.is_empty() {
            return BTreeSet::new();
        }
        ask(self.marks).lines().map(str::to_string).collect()
    }
}

pub fn leave_out_architecture(package: &str) -> String {
    if package.contains(REFERENCE) {
        return package.to_string();
    }
    let name = package.split(':').next().unwrap_or(package);
    name.to_string()
}

fn ask(words: &[&str]) -> String {
    let output = Command::new(words[0])
        .args(&words[1..])
        .env("LC_ALL", "C.UTF-8")
        .output()
        .unwrap();
    assert!(output.status.success(), "{words:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}
