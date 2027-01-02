use crate::applications::{Application, Identifier, RegistryKey, RegistryView, Source};
use crate::exec::owner::OwnerTools;
use crate::exec::owner::registered::offer::{describe_store_removal, describe_uninstaller};
use crate::exec::owner::registered::written::Surroundings;
use crate::model::{OwnerCommand, Target};
use crate::safety::tests::fixtures::TemporaryHome;

const PRODUCT: &str = "{0A1B2C3D-4E5F-6071-8293-A4B5C6D7E8F9}";
const TEXT: &str = r#""C:\Draw\unins000.exe" /LOG"#;

fn register(name: &str, is_product: bool) -> Application {
    let key = RegistryKey {
        view: RegistryView::Machine32,
        name: name.into(),
    };
    let product = is_product.then(|| Identifier::ProductCode(name.into()));
    let identifiers = [Identifier::RegistryKey(key)].into_iter().chain(product);
    Application {
        identifiers: identifiers.collect(),
        version: Some("2.1".into()),
        uninstaller: Some(TEXT.into()),
        ..Application::new(Source::Registered, "Acme Draw".into())
    }
}

fn describe(application: &Application) -> Target {
    let around = Surroundings {
        is_elevated: false,
        windows: r"C:\Windows".into(),
        temporary: Vec::new(),
        find_real_file: &|file| (!file.contains('/')).then(|| file.to_string()),
        find_product_name: &|_| Some("Acme Draw".into()),
    };
    describe_uninstaller(application, &around).unwrap()
}

fn read(target: &Target) -> (OwnerCommand, Vec<&str>, Vec<&str>, &str) {
    let Target::Owner {
        command,
        command_line,
        extra,
        place: None,
        shown: Some(shown),
        ..
    } = target
    else {
        panic!("{target:?}");
    };
    let words = command_line.iter().map(String::as_str).collect();
    (
        *command,
        words,
        extra.iter().map(String::as_str).collect(),
        shown,
    )
}

#[test]
fn the_target_holds_the_key_the_command_and_the_version() {
    let target = describe(&register("Acme Draw_is1", false));
    let expected = (
        OwnerCommand::RegisteredUninstaller,
        vec![r"C:\Draw\unins000.exe", "/LOG"],
        vec![r"HKLM32\Acme Draw_is1"],
        "\"C:\\Draw\\unins000.exe\" /LOG\nAcme Draw 2.1",
    );
    assert_eq!(read(&target), expected);
}

#[test]
fn a_product_is_removed_by_windows_installer_with_our_words_only() {
    let target = describe(&register(PRODUCT, true));
    let (command, words, extra, _) = read(&target);
    assert_eq!(command, OwnerCommand::MsiRemove);
    let program = r"C:\Windows\System32\msiexec.exe";
    assert_eq!(words, [program, "/x", PRODUCT, "/passive", "/norestart"]);
    assert_eq!(extra, [&format!(r"HKLM32\{PRODUCT}"), PRODUCT]);
}

#[test]
fn a_command_that_changed_in_the_registry_is_refused() {
    let shown = register("Acme Draw_is1", false);
    let target = describe(&shown);
    assert_eq!(describe(&shown), target);
    for change in [
        |now: &mut Application| now.uninstaller = Some(r"C:\Draw\unins001.exe /LOG".into()),
        |now: &mut Application| now.uninstaller = Some(r"C:\Draw\unins000.exe /SILENT".into()),
        |now: &mut Application| now.version = Some("2.2".into()),
        |now: &mut Application| now.name = "Acme Paint".into(),
    ] {
        let mut now = shown.clone();
        change(&mut now);
        assert_ne!(describe(&now), target, "{now:?}");
    }
}

#[test]
fn a_store_package_goes_by_its_full_name() {
    let full_name = "Acme.Draw_2.1.0.0_x64__0a1b2c3d4e5f6";
    let package = Application {
        identifiers: vec![Identifier::Package(full_name.into())],
        ..Application::new(Source::Store, "Draw".into())
    };
    let target = describe_store_removal(&package).unwrap();
    let expected = (
        OwnerCommand::StoreRemove,
        vec![],
        vec![full_name],
        full_name,
    );
    assert_eq!(read(&target), expected);
    assert_eq!(describe_store_removal(&register("Draw", false)), None);
}

#[test]
fn a_script_cannot_answer_the_window_of_an_uninstaller() {
    let home = TemporaryHome::new();
    let mut tools = OwnerTools::in_folder(home.outer_folder());
    let program = describe(&register("Acme Draw_is1", false));
    let product = describe(&register(PRODUCT, true));
    for target in [&program, &product] {
        assert!(tools.check_somebody_answers(target.clone()).is_ok());
    }
    tools.expect_nobody();
    let refused = tools.check_somebody_answers(program).unwrap_err();
    assert!(refused.contains("a script cannot"), "{refused}");
    assert!(tools.check_somebody_answers(product).is_ok());
}

#[test]
fn made_up_tools_start_nothing_of_this_computer() {
    let home = TemporaryHome::new();
    let tools = OwnerTools::in_folder(home.outer_folder());
    for application in [register("Draw", false), register(PRODUCT, true)] {
        let refused = tools.offer_through_windows(&application).unwrap_err();
        assert!(refused.contains("starts no program"), "{refused}");
    }
}
