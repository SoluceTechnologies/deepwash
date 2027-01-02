use super::packages::write_package;
use crate::applications::{Application, Identifier, Source};
use crate::safety::protected::package_rows::{DEBIAN, PACMAN, PackageRow, REGISTERED, RPM, STORE};
use crate::safety::protected::packages::find_row;
use crate::safety::{System, find_protection};

const HOSTILE_PACKAGES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/hostile_packages.txt"
));

struct HostilePackage {
    table: &'static str,
    row: &'static str,
    name: &'static str,
    source: &'static str,
}

const TABLES: [(&str, &[PackageRow]); 5] = [
    ("apt", DEBIAN),
    ("rpm", RPM),
    ("pacman", PACMAN),
    ("store", STORE),
    ("registered", REGISTERED),
];

fn read_hostile_packages() -> Vec<HostilePackage> {
    let read = |line: &'static str| {
        let columns: Vec<&str> = line.split('|').map(str::trim).collect();
        let [table, row, name, source] = columns[..] else {
            panic!("a line with other columns: {line}");
        };
        HostilePackage {
            table,
            row,
            name,
            source,
        }
    };
    HOSTILE_PACKAGES.lines().map(read).collect()
}

fn list_names_of_rows() -> impl Iterator<Item = HostilePackage> {
    TABLES.into_iter().flat_map(|(table, rows)| {
        let plain_rows = rows.iter().filter(|(row, _)| !row.ends_with('*'));
        plain_rows.map(move |(row, _)| HostilePackage {
            table,
            row,
            name: row,
            source: "",
        })
    })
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
        "store" => vec![(
            System::Windows,
            Application {
                identifiers: vec![Identifier::StoreFamily(name.into())],
                ..Application::new(Source::Store, "Shown".into())
            },
        )],
        "registered" => vec![(
            System::Windows,
            Application::new(Source::Registered, name.into()),
        )],
        unknown => panic!("unknown table {unknown}"),
    }
}

#[test]
fn every_hostile_package_is_refused() {
    for hostile in read_hostile_packages()
        .into_iter()
        .chain(list_names_of_rows())
    {
        for (system, application) in describe(&hostile) {
            let name = hostile.name;
            assert!(find_protection(system, &application).is_some(), "{name}");
            if system != System::MacOs {
                let row = find_row(application.source, name);
                assert_eq!(row.map(|row| row.0), Some(hostile.row), "{name}");
            }
        }
    }
}

#[test]
fn every_row_with_a_pattern_has_a_hostile_package_and_every_windows_row_a_source() {
    let hostile_packages = read_hostile_packages();
    for (table, rows) in TABLES {
        for (row, _) in rows {
            let mut lines = hostile_packages.iter();
            let line = lines.find(|line| line.table == table && line.row == *row);
            let is_for_windows = ["store", "registered"].contains(&table);
            assert!(
                line.is_some() || !(row.ends_with('*') || is_for_windows),
                "{table} {row}"
            );
            if is_for_windows {
                assert!(line.unwrap().source.starts_with("https://"), "{row}");
            }
        }
    }
}
