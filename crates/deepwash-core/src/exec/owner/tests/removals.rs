use crate::exec::owner::answer::accepts_values;
use crate::exec::owner::removals::REMOVALS;
use crate::exec::owner::row::{AskedAgain, Emptied, FIRST_VALUE, PRIVATE_FOLDER};
use crate::exec::owner::table::{TABLE, find_row};
use crate::model::OwnerCommand;
use crate::safety::System;

const NEVER: [&str; 20] = [
    "purge",
    "--purge",
    "--autoremove",
    "--auto-remove",
    "--allow-remove-essential",
    "--force-yes",
    "--fix-broken",
    "--delete-data",
    "--force-remove",
    "--unused",
    "--all",
    "--clean-deps",
    "--cascade",
    "--recursive",
    "--nosave",
    "--nodeps",
    "-Rs",
    "-Rc",
    "--terminate",
    "--zap",
];

const LISTS_EVERY_REVISION: &str = "--all";

#[test]
fn every_removal_has_one_row_and_a_cask_has_none() {
    for command in OwnerCommand::UNINSTALLING {
        let rows = REMOVALS.iter().filter(|row| row.command == command);
        let count = usize::from(command != OwnerCommand::BrewUninstallCask);
        assert_eq!(rows.count(), count, "{command:?}");
        assert!(command.uninstalls());
        assert_eq!(OwnerCommand::find_cleaning(command.name()), None);
        let source = command.find_source().unwrap();
        let first = OwnerCommand::find_uninstalling(source);
        assert!(first == Some(command) || command == OwnerCommand::MsiRemove);
    }
    assert!(TABLE.iter().all(|row| !row.command.uninstalls()));
    for row in REMOVALS {
        let system = match row.command {
            OwnerCommand::LaunchctlBootout => System::MacOs,
            OwnerCommand::RegisteredUninstaller
            | OwnerCommand::MsiRemove
            | OwnerCommand::StoreRemove => System::Windows,
            _ => System::Linux,
        };
        assert_eq!(row.system, system, "{row:?}");
        assert_eq!(row.starts_a_program(), system != System::Windows);
        let has_codes = !row.codes_when_nothing_is_left.is_empty();
        assert_eq!(has_codes, system == System::MacOs);
    }
}

#[test]
fn no_removal_takes_settings_orphans_or_data() {
    for row in REMOVALS {
        let question = row.question.iter().flat_map(|question| question.arguments);
        let question = question.filter(|option| **option != LISTS_EVERY_REVISION);
        for argument in row.arguments.iter().chain(question) {
            assert!(!NEVER.contains(argument), "{row:?}");
            let is_plain = |letter: char| !";|&$`\n\"'".contains(letter);
            assert!(argument.chars().all(is_plain), "{row:?}");
        }
        assert_eq!(row.empties, Emptied::Nothing);
        assert!(row.kept_variables.is_empty() && !row.sources.is_empty());
        assert!(row.variables.is_empty() || !row.needs_administrator);
        let named = row.arguments.last();
        let is_named = named.is_some_and(|named| named.ends_with(FIRST_VALUE));
        assert!(is_named || row.system == System::Windows, "{row:?}");
    }
}

#[test]
fn orphans_stay_whatever_the_settings_say() {
    for (command, option) in [
        (
            OwnerCommand::AptRemove,
            "--option=APT::Get::AutomaticRemove=false",
        ),
        (
            OwnerCommand::DnfRemove,
            "--setopt=clean_requirements_on_remove=False",
        ),
        (OwnerCommand::ZypperRemove, "--no-clean-deps"),
        (OwnerCommand::FlatpakUninstall, "--no-related"),
        (OwnerCommand::FlatpakUninstallOfTheUser, "--no-related"),
    ] {
        let row = find_row(command, System::Linux).unwrap();
        assert!(row.arguments.contains(&option), "{command:?}");
        if let Some(question) = &row.question {
            let asks = question.arguments.contains(&option);
            assert!(asks || question.ends_with_the_command, "{command:?}");
        }
    }
}

#[test]
fn a_question_has_every_option_of_its_removal_and_changes_nothing() {
    for (command, only_asks, left_out) in [
        (OwnerCommand::AptRemove, "--simulate", ""),
        (
            OwnerCommand::DnfRemove,
            "--store={private}",
            "--disable-repo=*",
        ),
        (OwnerCommand::ZypperRemove, "--dry-run", ""),
        (OwnerCommand::PacmanRemove, "--print", "--noconfirm"),
        (OwnerCommand::SnapRemove, "list", ""),
    ] {
        let row = find_row(command, System::Linux).unwrap();
        let question = row.question.as_ref().unwrap();
        assert!(question.arguments.contains(&only_asks), "{command:?}");
        assert!(!row.arguments.contains(&only_asks));
        if command == OwnerCommand::SnapRemove {
            continue;
        }
        if question.ends_with_the_command {
            continue;
        }
        let options = row.arguments.iter().filter(|option| **option != left_out);
        let missing: Vec<_> = options
            .filter(|option| !question.arguments.contains(option))
            .collect();
        assert!(missing.is_empty(), "{command:?}: {missing:?}");
    }
}

#[test]
fn only_names_in_the_strict_form_of_their_source_are_accepted() {
    let accepts = |command, values: &[&str]| {
        let values: Vec<String> = values.iter().map(ToString::to_string).collect();
        accepts_values(find_row(command, System::Linux).unwrap(), &values)
    };
    let folder = if cfg!(windows) {
        r"C:\Users\zoe\flatpak"
    } else {
        "/home/zoe/.local/share/flatpak"
    };
    for (command, values) in [
        (
            OwnerCommand::AptRemove,
            ["g++:native", "lib-a1:i386"].as_slice(),
        ),
        (OwnerCommand::DnfRemove, &["Draw_2.x86_64"]),
        (OwnerCommand::PacmanRemove, &["draw"]),
        (OwnerCommand::SnapRemove, &["draw"]),
        (
            OwnerCommand::FlatpakUninstall,
            &["org.a.Draw/x86_64/stable"],
        ),
        (
            OwnerCommand::FlatpakUninstallOfTheUser,
            &["org.a.Draw/x86_64/stable", folder],
        ),
    ] {
        assert!(accepts(command, values), "{values:?}");
    }
    for (command, values) in [
        (OwnerCommand::AptRemove, [].as_slice()),
        (OwnerCommand::AptRemove, &["draw"]),
        (OwnerCommand::AptRemove, &["--purge:native"]),
        (OwnerCommand::AptRemove, &["draw:native", "-y"]),
        (OwnerCommand::AptRemove, &["dr*w:native"]),
        (OwnerCommand::DnfRemove, &["@base"]),
        (OwnerCommand::DnfRemove, &["/usr/bin/draw"]),
        (OwnerCommand::ZypperRemove, &["draw>1"]),
        (OwnerCommand::PacmanRemove, &["-draw"]),
        (OwnerCommand::SnapRemove, &["draw", "other"]),
        (OwnerCommand::SnapRemove, &["--purge"]),
        (OwnerCommand::FlatpakUninstall, &["org.a.Draw"]),
        (
            OwnerCommand::FlatpakUninstall,
            &["org.a.Draw/x86_64/stable", folder],
        ),
        (
            OwnerCommand::FlatpakUninstallOfTheUser,
            &["org.a.Draw/x86_64/stable"],
        ),
        (
            OwnerCommand::FlatpakUninstallOfTheUser,
            &["org.a.Draw/x86_64/stable", "flatpak"],
        ),
        (
            OwnerCommand::FlatpakUninstallOfTheUser,
            &["org.a.Draw/x86_64/stable", "/home/{place}"],
        ),
    ] {
        assert!(!accepts(command, values), "{command:?} {values:?}");
    }
}

#[test]
fn the_administrator_never_reads_or_writes_what_the_account_can_change() {
    const OF_THE_ACCOUNT: [&str; 5] = [PRIVATE_FOLDER, "~", "%LOCALAPPDATA%", "/tmp", "/home"];
    for row in TABLE.iter().chain(REMOVALS) {
        let question = row.question.iter();
        let with_sudo =
            question.filter(|question| question.asked_again != AskedAgain::ByTheGuardOnly);
        let asked: Vec<&str> = with_sudo
            .flat_map(|question| question.arguments)
            .copied()
            .collect();
        let of_the_account = |text: &str| OF_THE_ACCOUNT.iter().any(|place| text.contains(place));
        let given = row.arguments.iter().copied().chain(asked.iter().copied());
        let given: Vec<&str> = given.chain([row.empties.write()]).collect();
        let wrong = given.iter().find(|text| {
            row.needs_administrator && of_the_account(text) || text.contains(PRIVATE_FOLDER)
        });
        assert_eq!(wrong, None, "{row:?}");
        assert!(row.needs_administrator || asked.is_empty(), "{row:?}");
    }
}

#[test]
fn only_a_service_of_the_session_of_a_person_can_be_stopped() {
    let row = find_row(OwnerCommand::LaunchctlBootout, System::MacOs).unwrap();
    let accepts = |service: &str| accepts_values(row, &[service.to_string()]);
    assert!(accepts("gui/501/com.acme.draw.agent"));
    for service in [
        "gui/501",
        "gui/501/",
        "gui//com.acme.agent",
        "gui/501/com.apple.Finder",
        "gui/501/COM.APPLE.finder",
        "gui/501/com.acme/agent",
        "gui/501/com acme",
        "gui/501/-k",
        "gui/me/com.acme.agent",
        "system/com.acme.agent",
        "user/501/com.acme.agent",
        "com.acme.agent",
    ] {
        assert!(!accepts(service), "{service}");
    }
    assert!(!accepts_values(row, &[]));
}

#[test]
fn windows_is_given_a_key_a_product_or_a_package_and_nothing_else() {
    let code = "{0A1B2C3D-4E5F-6071-8293-A4B5C6D7E8F9}";
    let key = format!(r"HKLM64\{code}");
    let accepts = |command, values: &[&str]| {
        let row = find_row(command, System::Windows).unwrap();
        let values: Vec<String> = values.iter().map(ToString::to_string).collect();
        accepts_values(row, &values)
    };
    let registered = OwnerCommand::RegisteredUninstaller;
    assert!(accepts(registered, &[r"HKCU\Acme Draw_is1"]));
    for values in [
        &[][..],
        &["Draw"],
        &[r"HKCU\"],
        &[r"HKCR\Draw"],
        &[r"HKCU\a\b"],
        &[r"HKCU\Draw", "more"],
    ] {
        assert!(!accepts(registered, values), "{values:?}");
    }
    assert!(accepts(OwnerCommand::MsiRemove, &[&key, code]));
    for values in [
        &[key.as_str()][..],
        &[r"HKLM64\Draw", code],
        &[r"HKLM64\Draw", "Draw"],
        &[&key, r"C:\evil.msi"],
    ] {
        assert!(!accepts(OwnerCommand::MsiRemove, values), "{values:?}");
    }
    assert!(accepts(
        OwnerCommand::StoreRemove,
        &["Acme.Draw_2.1.0.0_x64__0a1b2c3d4e5f6"]
    ));
    for values in [&[][..], &["Acme Draw"], &["a", "b"], &["-x"]] {
        assert!(!accepts(OwnerCommand::StoreRemove, values), "{values:?}");
    }
}
