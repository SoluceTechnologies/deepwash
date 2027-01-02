use std::fs;
use std::path::Path;

use super::fixtures::MadeUpSystem;
use crate::exec::owner::private_folder::PrivateFolder;
use crate::exec::owner::removal_offer::{NoRemoval, Wanted};
use crate::exec::owner::{OwnerFolders, OwnerOffer, OwnerTools};
use crate::model::{CancelToken, OwnerCommand};
use crate::safety::System;

const APT: &str = "printf '%s\\n' \"$@\" > asked
echo '0 upgraded, 0 newly installed, 1 to remove and 0 not upgraded.'
echo 'Remv draw [1.0]'";
const DNF: &str = "printf '%s\\n' \"$@\" \"columns $DNF5_FORCE_COLUMNS\" > asked
folder=${1#*=}; echo log > \"$folder/dnf5.log\";
echo 'Package Arch Version Repository Size'
echo 'Removing:'
echo ' draw x86_64 1-1 made-up 1 MiB'
echo
echo 'Transaction Summary:'
echo ' Removing: 1 package'
echo 'Operation aborted by the user.' >&2
exit ";
const ZYPPER: &str = "echo \"$ZYPP_LOGFILE\" > asked
echo '<install-summary packages-to-change=\"1\"><to-remove><solvable type=\"package\" name=\"draw\" edition=\"1-1\" arch=\"x86_64\"/></to-remove></install-summary>'";

fn ask(
    system: &MadeUpSystem,
    tools: &OwnerTools,
    command: OwnerCommand,
    name: &str,
) -> Result<OwnerOffer, NoRemoval> {
    let folders = OwnerFolders {
        home: &system.home,
        local_data: &system.home,
    };
    let wanted = Wanted {
        name: name.into(),
        installation: None,
        what_is_known: None,
    };
    let command = (command, System::CURRENT);
    tools.offer_removal(command, &wanted, &folders, &CancelToken::new())
}

fn act_as_the_administrator(system: &MadeUpSystem) -> OwnerTools {
    let mut tools = system.tools();
    tools.is_administrator = true;
    tools
}

#[test]
fn a_simulation_of_apt_knows_only_what_is_installed_and_writes_nothing() {
    let system = MadeUpSystem::new();
    system.add_system_program("apt-get", APT);
    for tools in [system.tools(), act_as_the_administrator(&system)] {
        let offer = ask(&system, &tools, OwnerCommand::AptRemove, "draw:native");
        let target = offer.unwrap().target;
        let asked = system.read("asked");
        let asked: Vec<&str> = asked.lines().collect();
        for option in [
            "--option=Dir::Log::Planner=/dev/null",
            "--option=Dir::Log::Solver=/dev/null",
            "--simulate",
        ] {
            assert!(asked.contains(&option), "{asked:?}");
        }
        let words = target.find_command_line().unwrap();
        for option in [
            "--option=Dir::Etc::SourceList=/dev/null",
            "--option=Dir::Etc::SourceParts=/dev/null",
            "--option=Dir::Cache::pkgcache=",
            "--option=Dir::Cache::srcpkgcache=",
            "--option=DPkg::Lock::Timeout=0",
            "--option=APT::Solver=internal",
            "--option=APT::Planner=internal",
            "--option=APT::Get::allow-remove-essential=false",
        ] {
            assert!(words.iter().any(|word| word == option), "{words:?}");
        }
        let program = words.iter().position(|word| word.ends_with("apt-get"));
        assert!(
            asked.ends_with(
                &words[program.unwrap() + 1..]
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
            )
        );
    }
}

#[test]
fn the_log_and_the_cache_of_dnf_go_to_a_private_folder_that_is_gone_afterwards() {
    for code in [0, 1] {
        let system = MadeUpSystem::new();
        system.add_system_program("dnf5", &format!("{DNF}{code}"));
        let offer = ask(
            &system,
            &system.tools(),
            OwnerCommand::DnfRemove,
            "draw.x86_64",
        );
        assert_eq!(offer.unwrap().what_goes, ["draw.x86_64 1-1"]);
        let asked = system.read("asked");
        let asked: Vec<&str> = asked.lines().collect();
        let folder = asked[0].strip_prefix("--setopt=logdir=").unwrap();
        assert!(Path::new(folder).is_absolute());
        assert!(!Path::new(folder).exists());
        assert_eq!(asked[1], format!("--setopt=cachedir={folder}"));
        assert_eq!(asked[2], format!("--setopt=system_cachedir={folder}"));
        assert!(asked.contains(&"--no-plugins") && asked.contains(&"columns 500"));
    }
    let system = MadeUpSystem::new();
    system.add_system_program("dnf5", &format!("{DNF}2"));
    let refused = ask(
        &system,
        &system.tools(),
        OwnerCommand::DnfRemove,
        "draw.x86_64",
    );
    assert!(matches!(refused, Err(NoRemoval::Unknown(_))));
}

#[test]
fn a_private_folder_belongs_to_this_account_only_and_goes_with_its_contents() {
    use std::os::unix::fs::PermissionsExt;

    for is_administrator in [false, true] {
        let folder = PrivateFolder::make(is_administrator).unwrap();
        let path = folder.path().to_path_buf();
        let rights = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(rights & 0o777, 0o700);
        fs::write(path.join("log"), "").unwrap();
        drop(folder);
        assert!(!path.exists());
    }
}

#[test]
fn zypper_is_asked_by_the_administrator_only() {
    let system = MadeUpSystem::new();
    system.add_system_program("zypper", ZYPPER);
    let ask_with =
        |tools: OwnerTools| ask(&system, &tools, OwnerCommand::ZypperRemove, "draw.x86_64");
    let refused = ask_with(system.tools());
    assert!(matches!(refused, Err(NoRemoval::OnlyForTheAdministrator)));
    assert!(!system.root.join("asked").exists());
    let offer = ask_with(act_as_the_administrator(&system)).unwrap();
    assert_eq!(offer.what_goes, ["draw.x86_64 1-1"]);
    assert_eq!(system.read("asked"), "/dev/null\n");
}

#[test]
fn a_question_that_removes_a_folder_leaves_everything_else() {
    let system = MadeUpSystem::new();
    let outside = system.in_home("mine");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("file"), "").unwrap();
    let link = format!("/bin/ln -s '{}' \"$folder/link\"\necho", outside.display());
    let script = DNF.replacen("echo 'Package", &format!("{link}; echo 'Package"), 1);
    system.add_system_program("dnf5", &format!("{script}1"));
    ask(
        &system,
        &system.tools(),
        OwnerCommand::DnfRemove,
        "draw.x86_64",
    )
    .unwrap();
    assert!(outside.join("file").exists());
}

#[test]
fn a_cleaning_command_is_never_offered_as_a_removal_nor_the_reverse() {
    let system = MadeUpSystem::new();
    system.add_system_program("apt-get", APT);
    let refused = ask(
        &system,
        &system.tools(),
        OwnerCommand::AptClean,
        "draw:native",
    );
    assert!(matches!(refused, Err(NoRemoval::NoProgram(_))));
    assert!(system.offer(OwnerCommand::AptRemove).is_err());
    assert!(!system.root.join("asked").exists());
}
