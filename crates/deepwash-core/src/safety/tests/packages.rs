use std::path::Path;

use crate::applications::{
    Application, Identifier, Installed, Locked, Marking, PackageName, Source,
};
use crate::safety::protected::package_rows::{DEBIAN, NEEDED_FILES, PACMAN, PackageRow, RPM};
use crate::safety::protected::packages::{find_row, mark_what_holds_deepwash};
use crate::safety::{System, find_protected_package, find_protection};

const HOSTILE_PACKAGES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/hostile_packages.txt"
));

pub struct HostilePackage {
    pub table: &'static str,
    pub row: &'static str,
    pub name: &'static str,
}

pub fn read_hostile_packages() -> Vec<HostilePackage> {
    let read = |line: &'static str| {
        let columns: Vec<&str> = line.split('|').map(str::trim).collect();
        let [table, row, name] = columns[..] else {
            panic!("a line with other columns: {line}");
        };
        HostilePackage { table, row, name }
    };
    HOSTILE_PACKAGES.lines().map(read).collect()
}

fn write_package(source: Source, name: &str) -> Application {
    Application {
        identifiers: vec![Identifier::Package(name.into())],
        ..Application::new(source, name.into())
    }
}

fn describe(hostile: &HostilePackage) -> Vec<(System, Application)> {
    let name = hostile.name;
    let linux = |source| (System::Linux, write_package(source, name));
    let bundle = Application::new(Source::Bundle, name.into());
    match hostile.table {
        "apt" => vec![linux(Source::Apt)],
        "rpm" => vec![linux(Source::Dnf), linux(Source::Zypper)],
        "pacman" => vec![linux(Source::Pacman)],
        "bundle" => vec![(
            System::MacOs,
            Application {
                identifiers: vec![Identifier::BundleId(name.into())],
                ..bundle
            },
        )],
        "place" => vec![(
            System::MacOs,
            Application {
                place: Some(name.into()),
                ..bundle
            },
        )],
        "file" => Vec::new(),
        unknown => panic!("unknown table {unknown}"),
    }
}

#[test]
fn every_hostile_package_is_refused() {
    for hostile in read_hostile_packages() {
        for (system, application) in describe(&hostile) {
            let name = hostile.name;
            assert!(find_protection(system, &application).is_some(), "{name}");
            if system == System::Linux {
                let row = find_row(application.source, name);
                assert_eq!(row.map(|row| row.0), Some(hostile.row), "{name}");
            }
        }
    }
}

#[test]
fn every_row_has_a_hostile_package() {
    let hostile_packages = read_hostile_packages();
    let tables: [(&str, &[PackageRow]); 4] = [
        ("apt", DEBIAN),
        ("rpm", RPM),
        ("pacman", PACMAN),
        ("file", NEEDED_FILES),
    ];
    for (table, rows) in tables {
        for (row, _) in rows {
            let mut lines = hostile_packages.iter();
            let is_tested = lines.any(|line| line.table == table && line.row == *row);
            assert!(is_tested, "{table} {row}");
        }
    }
}

#[test]
fn a_package_that_only_looks_like_a_protected_one_can_go() {
    for (source, name) in [
        (Source::Apt, "aptitude"),
        (Source::Apt, "grubby"),
        (Source::Apt, "libc6-dbg"),
        (Source::Dnf, "sudoku"),
        (Source::Dnf, "network-manager"),
        (Source::Pacman, "grub-customizer"),
        (Source::Cask, "apt"),
        (Source::Flatpak { user: true }, "systemd"),
    ] {
        let application = write_package(source, name);
        assert_eq!(find_protection(System::Linux, &application), None, "{name}");
    }
    let bundle = Application {
        identifiers: vec![Identifier::BundleId("com.applesauce.draw".into())],
        place: Some("/Systems/Draw.app".into()),
        ..Application::new(Source::Bundle, "Draw".into())
    };
    assert_eq!(find_protection(System::MacOs, &bundle), None);
}

#[test]
fn an_unknown_marking_refuses() {
    let application = Application {
        marking: Marking::Unknown,
        ..write_package(Source::Apt, "acme-draw")
    };
    assert!(find_protection(System::Linux, &application).is_some());
}

fn name_packages(source: Source, names: &[&str]) -> Vec<PackageName> {
    let name = |name: &&str| PackageName {
        source,
        name: (*name).into(),
    };
    names.iter().map(name).collect()
}

fn install(applications: Vec<Application>) -> Installed {
    Installed {
        others: applications,
        ..Installed::default()
    }
}

#[test]
fn a_protected_package_among_the_others_refuses_the_whole() {
    let installed = install(vec![
        write_package(Source::Apt, "acme-draw"),
        write_package(Source::Apt, "libacme1:amd64"),
        write_package(Source::Apt, "network-manager"),
        Application {
            marking: Marking::Needed("made-up reason"),
            ..write_package(Source::Apt, "acme-base:amd64")
        },
    ]);
    let find = |names: &[&str]| {
        let names = name_packages(Source::Apt, names);
        let found = find_protected_package(System::Linux, &names, &installed);
        found.map(|(package, _)| package.name.clone())
    };
    assert_eq!(find(&["acme-draw", "libacme1"]), None);
    assert_eq!(find(&[]), None);
    for hostile in ["network-manager", "acme-base", "acme-base:amd64"] {
        let found = find(&["acme-draw", hostile, "libacme1"]);
        assert_eq!(found.as_deref(), Some(hostile));
    }
}

#[test]
fn a_package_that_nobody_listed_refuses_the_whole() {
    let installed = install(vec![write_package(Source::Apt, "acme-draw:amd64")]);
    for (source, name) in [
        (Source::Apt, "acme-unknown"),
        (Source::Apt, "acme-draw:i386"),
        (Source::Dnf, "acme-draw"),
    ] {
        let names = name_packages(source, &[name]);
        let found = find_protected_package(System::Linux, &names, &installed);
        assert!(found.is_some(), "{name}");
    }
}

#[test]
fn the_application_that_holds_deepwash_is_protected() {
    for (system, place, program, is_protected) in [
        (
            System::MacOs,
            "/Applications/Deepwash.app",
            "/applications/deepwash.app/Contents/MacOS/deepwash",
            true,
        ),
        (
            System::Windows,
            r"C:\Tools\Deepwash",
            r"c:\tools\deepwash\deepwash.exe",
            true,
        ),
        (
            System::Linux,
            "/opt/images/deepwash",
            "/opt/images/deepwash",
            true,
        ),
        (System::Linux, "/opt/deep", "/opt/deepwash", false),
    ] {
        let mut application = Application {
            place: Some(place.into()),
            ..Application::new(Source::Bundle, "Deepwash".into())
        };
        mark_what_holds_deepwash(system, &mut application, Path::new(program));
        let found = find_protection(system, &application);
        assert_eq!(found.is_some(), is_protected, "{place}");
    }
}

#[test]
fn a_protected_application_is_shown_as_locked() {
    let application = write_package(Source::Apt, "gnome-shell");
    let installed = install(vec![application]).finish(System::Linux, None);
    assert!(matches!(
        installed.others[0].locked,
        Some(Locked::System(_))
    ));
}
