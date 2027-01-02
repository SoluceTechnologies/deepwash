use std::path::PathBuf;

use super::registered::{describe_registered, list_with};
use super::shared::{Provider, SharedProducts};
use super::store::describe_packages;
use crate::applications::{
    Application, Identifier, Locked, Marking, RegistryKey, RegistryView, Source,
};
use crate::model::Size;
use crate::platform::{RegistrySubkey, StorePackage};
use crate::safety::System;

const PRODUCT_CODE: &str = "{0A1B2C3D-4E5F-6071-8293-A4B5C6D7E8F9}";

fn write_subkey(name: &str, texts: &[(&str, &str)], numbers: &[(&str, u32)]) -> RegistrySubkey {
    let own_text = |(name, text): &(&str, &str)| ((*name).to_string(), (*text).to_string());
    let own_number = |(name, number): &(&str, u32)| ((*name).to_string(), *number);
    RegistrySubkey {
        name: name.into(),
        texts: texts.iter().map(own_text).collect(),
        numbers: numbers.iter().map(own_number).collect(),
        problem: None,
    }
}

fn list_names(applications: &[Application]) -> Vec<&str> {
    let names = applications.iter();
    names.map(|found| found.name.as_str()).collect()
}

#[test]
fn a_registered_application_is_described() {
    let texts = [
        ("DisplayName", "Acme\u{7} Draw"),
        ("DisplayVersion", "2.1"),
        ("Publisher", "Acme"),
        ("InstallLocation", r#""C:\Program Files\Acme Draw""#),
        ("UninstallString", r#""C:\Program Files\Acme Draw\u.exe""#),
    ];
    let subkey = write_subkey("Acme Draw_is1", &texts, &[("EstimatedSize", 2_000)]);
    let installed = describe_registered(
        RegistryView::Machine32,
        vec![subkey],
        Some(&SharedProducts::find(&[])),
    );
    let [draw] = &installed.applications[..] else {
        panic!("{installed:?}");
    };
    assert_eq!(draw.source, Source::Registered);
    assert_eq!(draw.name, "Acme\u{fffd} Draw");
    assert_eq!(draw.version.as_deref(), Some("2.1"));
    assert_eq!(
        draw.place,
        Some(PathBuf::from(r"C:\Program Files\Acme Draw"))
    );
    assert_eq!(draw.size, Size::Estimated(2_048_000));
    assert_eq!(draw.locked, None);
    let key = RegistryKey {
        view: RegistryView::Machine32,
        name: "Acme Draw_is1".into(),
    };
    assert_eq!(draw.identifiers, [Identifier::RegistryKey(key)]);
}

#[test]
fn only_a_product_of_windows_installer_has_a_product_code() {
    let texts = [("DisplayName", "Draw")];
    for (name, installer, has_code) in [
        (PRODUCT_CODE, 1, true),
        (PRODUCT_CODE, 0, false),
        ("{0A1B2C3D}", 1, false),
        ("Draw", 1, false),
    ] {
        let subkey = write_subkey(name, &texts, &[("WindowsInstaller", installer)]);
        let installed = describe_registered(
            RegistryView::User,
            vec![subkey],
            Some(&SharedProducts::find(&[])),
        );
        let draw = &installed.applications[0];
        let code = Identifier::ProductCode(name.into());
        assert_eq!(draw.identifiers.contains(&code), has_code, "{name}");
        let wanted = (!has_code).then_some(Locked::NoUninstaller);
        assert_eq!(draw.locked, wanted, "{name}");
    }
}

#[test]
fn a_registered_entry_that_is_an_update_or_a_system_component_is_left_out() {
    let update = [("DisplayName", "Update"), ("ParentKeyName", "Acme Draw")];
    let subkeys = vec![
        write_subkey("update", &update, &[]),
        write_subkey(
            "component",
            &[("DisplayName", "Component")],
            &[("SystemComponent", 1)],
        ),
        write_subkey("nameless", &[("DisplayName", "  ")], &[]),
        write_subkey(
            "draw",
            &[("DisplayName", "Draw")],
            &[("SystemComponent", 0)],
        ),
    ];
    let installed = describe_registered(
        RegistryView::Machine64,
        subkeys,
        Some(&SharedProducts::find(&[])),
    );
    assert_eq!(list_names(&installed.applications), ["Draw"]);
    assert_eq!(
        list_names(&installed.others),
        ["Update", "Component", "nameless"]
    );
    assert_eq!(installed.unreadable, []);
}

#[test]
fn a_registry_key_that_cannot_be_read_never_hides_the_others() {
    let damaged = RegistrySubkey {
        problem: Some("Access is denied".into()),
        ..write_subkey("closed", &[], &[])
    };
    let draw = write_subkey("draw", &[("DisplayName", "Draw")], &[]);
    let installed = describe_registered(
        RegistryView::User,
        vec![damaged, draw],
        Some(&SharedProducts::find(&[])),
    );
    assert_eq!(list_names(&installed.applications), ["Draw"]);
    assert!(installed.unreadable[0].why.contains("'closed'"));
}

#[test]
fn a_place_that_is_not_on_a_lettered_disk_is_not_kept() {
    for place in [
        "",
        r"\\server\share\Draw",
        "Draw",
        "C:",
        r"%ProgramFiles%\Draw",
    ] {
        let texts = [("DisplayName", "Draw"), ("InstallLocation", place)];
        let subkey = write_subkey("draw", &texts, &[]);
        let installed = describe_registered(
            RegistryView::User,
            vec![subkey],
            Some(&SharedProducts::find(&[])),
        );
        assert_eq!(installed.applications[0].place, None, "{place}");
    }
}

fn write_package(name: &str, is_an_application: bool) -> StorePackage {
    StorePackage {
        family: format!("{name}_0a1b2c3d4e5f6"),
        full_name: format!("{name}_2.1.0.0_x64__0a1b2c3d4e5f6"),
        display_name: Some(format!("{name} shown")),
        is_an_application,
        has_an_entry_to_start_it: true,
        is_signed_as_a_part_of_windows: Some(false),
        ..StorePackage::default()
    }
}

#[test]
fn a_framework_of_the_store_is_left_out() {
    let packages = vec![
        write_package("Acme.Draw", true),
        write_package("Acme.Framework", false),
    ];
    let installed = describe_packages(packages);
    assert_eq!(list_names(&installed.applications), ["Acme.Draw shown"]);
    assert_eq!(list_names(&installed.others), ["Acme.Framework shown"]);
    assert_eq!(
        installed.applications[0].identifiers,
        [
            Identifier::StoreFamily("Acme.Draw_0a1b2c3d4e5f6".into()),
            Identifier::Package("Acme.Draw_2.1.0.0_x64__0a1b2c3d4e5f6".into()),
        ]
    );
}

#[test]
fn a_store_package_without_a_readable_name_keeps_the_one_of_its_family() {
    for shown in [None, Some("ms-resource:AppName"), Some("")] {
        let package = StorePackage {
            display_name: shown.map(Into::into),
            ..write_package("Acme.Draw", true)
        };
        let installed = describe_packages(vec![package]);
        assert_eq!(list_names(&installed.applications), ["Acme.Draw"]);
    }
}

#[test]
fn a_store_package_that_does_not_tell_what_it_is_is_counted() {
    let packages = vec![StorePackage::default(), write_package("Acme.Draw", true)];
    let installed = describe_packages(packages);
    assert_eq!(installed.applications.len(), 1);
    assert_eq!(installed.unreadable.len(), 1);
}

#[test]
fn what_windows_or_its_maker_marks_is_needed() {
    let describe = |numbers: &[(&str, u32)], shared: Option<&SharedProducts>| {
        let subkey = write_subkey(PRODUCT_CODE, &[("DisplayName", "Draw")], numbers);
        let mut installed = describe_registered(RegistryView::User, vec![subkey], shared);
        installed.applications.append(&mut installed.others);
        installed.applications[0].marking
    };
    let nothing = SharedProducts::find(&[]);
    assert_eq!(describe(&[], Some(&nothing)), Marking::Ordinary);
    assert_eq!(
        describe(&[("NoRemove", 0)], Some(&nothing)),
        Marking::Ordinary
    );
    for name in ["NoRemove", "SystemComponent"] {
        let marking = describe(&[(name, 1)], Some(&nothing));
        assert!(matches!(marking, Marking::Needed(_)), "{name}");
    }
    assert_eq!(describe(&[], None), Marking::Unknown);
    let provider = |dependents: &[&str]| Provider {
        name: "Acme.Runtime,v2".into(),
        product: PRODUCT_CODE.to_lowercase(),
        dependents: dependents.iter().map(ToString::to_string).collect(),
    };
    for (dependents, is_needed) in [
        ([PRODUCT_CODE].as_slice(), false),
        (&[], false),
        (&[PRODUCT_CODE, "{another product}"], true),
    ] {
        let shared = SharedProducts::find(&[provider(dependents)]);
        let marking = describe(&[], Some(&shared));
        assert_eq!(matches!(marking, Marking::Needed(_)), is_needed);
    }
}

#[test]
fn a_store_package_signed_as_windows_or_without_an_answer_is_protected() {
    for (answer, is_protected) in [(Some(true), true), (None, true), (Some(false), false)] {
        let package = StorePackage {
            is_signed_as_a_part_of_windows: answer,
            ..write_package("Acme.Draw", true)
        };
        let installed = describe_packages(vec![package]).finish(System::Windows, None);
        let locked = installed.applications[0].locked;
        assert_eq!(matches!(locked, Some(Locked::System(_))), is_protected);
    }
}

#[test]
fn the_32_bit_and_the_user_view_are_read_too() {
    let read = |view| match view {
        RegistryView::Machine64 => Err(std::io::Error::other("made-up failure")),
        _ => {
            let name = format!("{view:?}");
            Ok(vec![write_subkey(&name, &[("DisplayName", &name)], &[])])
        }
    };
    let installed = list_with(&read, Ok(SharedProducts::find(&[])));
    assert_eq!(list_names(&installed.applications), ["Machine32", "User"]);
    assert_eq!(installed.unreadable.len(), 1);
}

#[test]
fn a_store_package_without_an_entry_to_start_it_is_counted_and_not_offered() {
    let hidden = StorePackage {
        has_an_entry_to_start_it: false,
        ..write_package("Acme.Helper", true)
    };
    let installed = describe_packages(vec![hidden, write_package("Acme.Draw", true)]);
    assert_eq!(list_names(&installed.applications), ["Acme.Draw shown"]);
    assert_eq!(list_names(&installed.others), ["Acme.Helper shown"]);
    assert_eq!(installed.unreadable, []);
    assert!(installed.notes[0].contains("Start menu: 1."));
}
