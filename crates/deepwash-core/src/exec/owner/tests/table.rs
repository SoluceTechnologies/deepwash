use crate::exec::owner::OwnerTools;
use crate::exec::owner::row::{Emptied, PLACE};
use crate::exec::owner::table::{find_row, list_rows};
use crate::model::{OwnerCommand, Tool};
use crate::safety::System;

const SYSTEMS: [System; 3] = [System::Linux, System::MacOs, System::Windows];
const SHELLS: [&str; 8] = [
    "sh",
    "bash",
    "zsh",
    "cmd",
    "powershell",
    "pwsh",
    "env",
    "xargs",
];
const NEVER: [&str; 16] = [
    "--delete-data",
    "--force-pkgs-dirs",
    "--packages",
    "--all",
    "-a",
    "-d",
    "--delete-old",
    "--delete-older-than",
    "--purge",
    "--pending",
    "--rollback",
    "--force",
    "--rotate",
    "/ResetBase",
    "/SPSuperseded",
    "distclean",
];

#[test]
fn every_command_has_one_row_for_each_of_its_systems() {
    for command in OwnerCommand::CLEANING {
        let count = |system| {
            let rows = list_rows();
            rows.filter(|row| row.command == command && row.system == system)
                .count()
        };
        let counts = SYSTEMS.map(count);
        assert!(counts.iter().all(|count| *count <= 1), "{command:?}");
        assert!(counts.contains(&1), "{command:?}");
        assert_eq!(OwnerCommand::find_cleaning(command.name()), Some(command));
    }
    assert_eq!(OwnerCommand::find_cleaning("apt-get"), None);
}

#[test]
fn no_row_starts_a_shell_or_holds_an_argument_that_takes_more_than_a_cache() {
    for row in list_rows() {
        assert!(!SHELLS.contains(&row.program), "{row:?}");
        let is_plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
        let needs_no_program = matches!(
            row.command,
            OwnerCommand::RecycleBin | OwnerCommand::WindowsTemp
        );
        assert_eq!(row.starts_a_program(), !needs_no_program, "{row:?}");
        assert!(row.program.chars().all(is_plain));
        let question = row.question.iter().flat_map(|question| question.arguments);
        for argument in row.arguments {
            assert!(!NEVER.contains(argument), "{row:?}");
        }
        for argument in row.arguments.iter().chain(question) {
            assert!(
                !argument.contains([' ', ';', '|', '&', '$', '`', '\n']),
                "{row:?}"
            );
        }
    }
}

#[test]
fn every_row_names_its_pages_and_the_folder_that_it_empties() {
    for row in list_rows() {
        assert!(!row.sources.is_empty(), "{row:?}");
        let are_pages = row.sources.iter().all(|page| page.starts_with("https://"));
        assert!(are_pages, "{row:?}");
        let has_no_folder = row.empties == Emptied::Nothing;
        assert_eq!(row.empties.write().is_empty(), has_no_folder, "{row:?}");
        assert!(row.longest_time.as_secs() >= 300, "{row:?}");
    }
}

#[test]
fn a_command_as_the_administrator_has_no_variable_and_keeps_none_of_the_person() {
    for row in list_rows().filter(|row| row.needs_administrator) {
        assert!(row.variables.is_empty(), "{row:?}");
        assert!(row.kept_variables.is_empty(), "{row:?}");
        assert!(!row.may_be_preselected(), "{row:?}");
    }
}

#[test]
fn only_a_command_that_empties_its_place_or_answers_shows_what_goes() {
    let shows = |command| {
        let row = find_row(command, System::Linux).unwrap();
        row.shows_what_goes()
    };
    assert!(shows(OwnerCommand::UvCacheClean));
    assert!(shows(OwnerCommand::PacmanCache));
    assert!(shows(OwnerCommand::SnapOldRevisions));
    for command in [
        OwnerCommand::JournalVacuum,
        OwnerCommand::FlatpakUnused,
        OwnerCommand::NixGarbage,
        OwnerCommand::PnpmStorePrune,
        OwnerCommand::ApkCacheClean,
    ] {
        assert!(!shows(command), "{command:?}");
    }
}

#[test]
fn every_command_names_its_folder_but_those_that_cannot() {
    let cannot = [
        OwnerCommand::JournalVacuum,
        OwnerCommand::SnapOldRevisions,
        OwnerCommand::FlatpakUnused,
        OwnerCommand::NixGarbage,
        OwnerCommand::RpmOstreeClean,
        OwnerCommand::ComponentStore,
        OwnerCommand::RecycleBin,
        OwnerCommand::SystemCaches,
        OwnerCommand::WindowsTemp,
        OwnerCommand::ForgetNames,
    ];
    for row in list_rows() {
        let variables = row.variables.iter().map(|(_, value)| value);
        let mut texts = row.arguments.iter().chain(variables);
        let names_it = texts.any(|text| text.contains(PLACE));
        assert_eq!(names_it, !cannot.contains(&row.command), "{row:?}");
    }
}

#[test]
fn a_command_frees_space_when_it_belongs_to_the_caches_and_only_then() {
    for row in list_rows() {
        let is_about_a_cache = row.command.belongs_to() == Tool::Clean;
        assert_eq!(row.empties.frees_space(), is_about_a_cache, "{row:?}");
        if !is_about_a_cache {
            assert!(row.also_changes.is_empty() && row.question.is_none());
            assert!(row.variables.is_empty() && row.kept_variables.is_empty());
        }
    }
}

#[test]
fn the_administrator_never_reads_or_writes_what_the_account_can_change() {
    const OF_THE_ACCOUNT: [&str; 6] =
        ["~", "%LOCALAPPDATA%", "/tmp", "/var/tmp", "/home", "/Users"];
    for row in list_rows().filter(|row| row.needs_administrator) {
        let question = row.question.iter().flat_map(|question| question.arguments);
        let given = row.arguments.iter().chain(question).copied();
        let mut given = given.chain([row.empties.write()]);
        let of_the_account = |text: &&str| OF_THE_ACCOUNT.iter().any(|place| text.contains(place));
        assert_eq!(given.find(of_the_account), None, "{row:?}");
    }
}

#[test]
fn a_command_as_the_administrator_names_its_folder_only_where_its_way_is_checked() {
    for row in list_rows().filter(|row| row.needs_administrator) {
        assert!(
            row.system == System::Linux || !row.names_its_place(),
            "{row:?}"
        );
    }
}

#[test]
fn a_row_reads_as_a_command_in_the_list_of_rules() {
    let row = find_row(OwnerCommand::AptClean, System::Linux).unwrap();
    let words = [
        "apt-get",
        "-o",
        "Dir::Cache::Archives=/var/cache/apt/archives",
        "clean",
    ];
    assert_eq!(row.list_words(), words);
    let row = find_row(OwnerCommand::SnapOldRevisions, System::Linux).unwrap();
    let words = ["snap", "remove", "--revision=REVISION", "NAME"];
    assert_eq!(row.list_words(), words);
    assert!(matches!(row.empties, Emptied::Whole(_)));
}

#[test]
fn a_row_without_a_program_writes_no_command_and_is_offered_by_windows_alone() {
    let row = find_row(OwnerCommand::RecycleBin, System::Windows).unwrap();
    assert!(row.list_words().is_empty() && !row.needs_administrator);
    assert!(row.shows_what_goes());
    let system = tempfile::TempDir::new().unwrap();
    let tools = OwnerTools::in_folder(system.path());
    assert!(!tools.has_program(OwnerCommand::RecycleBin, System::Windows));
    let tools = OwnerTools::of_this_computer();
    let is_there = tools.has_program(OwnerCommand::RecycleBin, System::Windows);
    assert_eq!(is_there, cfg!(windows));
}

#[test]
fn the_journal_of_another_computer_is_never_reached() {
    let row = find_row(OwnerCommand::JournalVacuum, System::Linux).unwrap();
    assert_eq!(row.arguments, ["--vacuum-time=14days"]);
    assert_eq!(row.empties.write(), "/var/log/journal");
    assert_eq!(row.also_changes, ["/run/log/journal"]);
}
