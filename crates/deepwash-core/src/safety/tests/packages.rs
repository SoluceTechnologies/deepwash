use std::path::Path;

use crate::applications::{
    Application, Identifier, Installed, Locked, Marking, PackageName, Source,
};
use crate::safety::protected::packages::mark_what_holds_deepwash;
use crate::safety::{System, find_protected_package, find_protection};

pub fn write_package(source: Source, name: &str) -> Application {
    Application {
        identifiers: vec![Identifier::Package(name.into())],
        ..Application::new(source, name.into())
    }
}

#[test]
fn a_package_that_only_looks_like_a_protected_one_can_go() {
    for (source, name) in [
        (Source::Apt, "aptitude"),
        (Source::Apt, "grubby"),
        (Source::Apt, "grub-customizer"),
        (Source::Pacman, "linux"),
        (Source::Apt, "grub-theme-starfield"),
        (Source::Pacman, "linux-firmware"),
        (Source::Registered, "Microsoft Visual Studio Code"),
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
fn what_builds_the_start_image_or_opens_the_root_disk_is_protected() {
    for (source, name) in [
        (Source::Apt, "initramfs-tools"),
        (Source::Apt, "initramfs-tools-core"),
        (Source::Apt, "dracut"),
        (Source::Apt, "cryptsetup-initramfs"),
        (Source::Apt, "lvm2:amd64"),
        (Source::Dnf, "dracut.x86_64"),
        (Source::Zypper, "lvm2.x86_64"),
        (Source::Pacman, "mkinitcpio"),
        (Source::Pacman, "cryptsetup"),
    ] {
        let application = write_package(source, name);
        assert!(
            find_protection(System::Linux, &application).is_some(),
            "{name}"
        );
    }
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

#[test]
fn a_place_that_is_a_whole_disk_is_refused_with_a_true_reason() {
    let mut application = Application {
        place: Some(r"C:\".into()),
        ..Application::new(Source::Registered, "Draw".into())
    };
    let program = Path::new(r"C:\Tools\deepwash.exe");
    mark_what_holds_deepwash(System::Windows, &mut application, program);
    let reason = find_protection(System::Windows, &application).unwrap();
    assert!(reason.contains("whole disk"), "{reason}");
}

#[test]
fn docker_desktop_is_protected_because_its_uninstaller_deletes_volumes() {
    let docker = Application::new(Source::Registered, "Docker Desktop".into());
    let why = find_protection(System::Windows, &docker);
    assert!(why.is_some_and(|why| why.contains("volume")), "{why:?}");
}
