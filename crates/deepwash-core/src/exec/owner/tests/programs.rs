use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};

use super::fixtures::{MadeUpSystem, make_folder, read_words};
use crate::exec::owner::NotOffered;
use crate::model::OwnerCommand;

const ARCHIVES: &str = "var/cache/apt/archives";

fn prepare_apt() -> MadeUpSystem {
    let system = MadeUpSystem::new();
    system.fill(&system.in_root(ARCHIVES), 10);
    system
}

#[test]
fn an_administrator_program_is_never_taken_from_path() {
    let system = prepare_apt();
    system.add_user_program("apt-get", "true > started");
    assert_eq!(
        system.offer(OwnerCommand::AptClean),
        Err(NotOffered::NoProgram)
    );
    let program = system.add_system_program("apt-get", "exit 0");
    let target = system.offer_only(OwnerCommand::AptClean);
    assert_eq!(read_words(&target)[1], program.to_str().unwrap());
}

#[test]
fn an_administrator_program_that_others_may_change_is_not_used() {
    let system = prepare_apt();
    let program = system.add_system_program("apt-get", "exit 0");
    let folder = program.parent().unwrap();
    for changeable in [program.as_path(), folder, &system.root] {
        for mode in [0o775, 0o757] {
            fs::set_permissions(changeable, Permissions::from_mode(mode)).unwrap();
            let answer = system.offer(OwnerCommand::AptClean);
            assert_eq!(answer, Err(NotOffered::NoProgram), "{changeable:?}");
        }
        fs::set_permissions(changeable, Permissions::from_mode(0o755)).unwrap();
    }
    system.offer_only(OwnerCommand::AptClean);
}

#[test]
fn a_link_of_the_system_is_followed_and_one_that_leads_outside_is_not() {
    let system = prepare_apt();
    let real = system.add_program("usr/lib", "apt-get", "exit 0");
    make_folder(&system.in_root("usr/bin"));
    let link = system.in_root("usr/bin/apt-get");
    symlink(&real, &link).unwrap();
    system.offer_only(OwnerCommand::AptClean);
    fs::set_permissions(&real, Permissions::from_mode(0o777)).unwrap();
    assert_eq!(
        system.offer(OwnerCommand::AptClean),
        Err(NotOffered::NoProgram)
    );
    fs::remove_file(&link).unwrap();
    let outside = MadeUpSystem::new().add_system_program("apt-get", "exit 0");
    symlink(outside, &link).unwrap();
    assert_eq!(
        system.offer(OwnerCommand::AptClean),
        Err(NotOffered::NoProgram)
    );
}

#[test]
fn a_command_without_its_folder_has_nothing_to_do() {
    let system = MadeUpSystem::new();
    system.add_system_program("apt-get", "exit 0");
    assert_eq!(
        system.offer(OwnerCommand::AptClean),
        Err(NotOffered::NothingToDo)
    );
}

#[test]
fn a_question_that_fails_is_not_an_empty_answer() {
    let system = MadeUpSystem::new();
    system.add_system_program("snap", "echo 'cannot talk to snapd' >&2; exit 1");
    let answer = system.offer(OwnerCommand::SnapOldRevisions);
    let Err(NotOffered::Unknown(reason)) = answer else {
        panic!("{answer:?}");
    };
    assert!(reason.contains("cannot talk to snapd"), "{reason}");
}

#[test]
fn a_question_has_fixed_arguments_and_a_clean_environment() {
    let system = MadeUpSystem::new();
    let cache = system.in_root("var/cache/pacman/pkg");
    system.fill(&cache, 10);
    system.add_system_program(
        "paccache",
        "echo \"$@\" > asked; /usr/bin/env > variables; echo a-1-1-any.pkg.tar.zst",
    );
    let target = system.offer_only(OwnerCommand::PacmanCache);
    let expected = format!(
        "--dryrun --verbose --nocolor --cachedir {}\n",
        cache.display()
    );
    assert_eq!(system.read("asked"), expected);
    let variables = system.read("variables");
    let is_expected = |line: &str| {
        let name = line.split('=').next().unwrap();
        let usual = ["HOME", "LOGNAME", "TMPDIR", "USER", "PATH", "LC_ALL"];
        usual.contains(&name) || ["PWD", "OLDPWD", "SHLVL", "_"].contains(&name)
    };
    assert!(variables.lines().all(is_expected), "{variables}");
    assert!(variables.contains("LC_ALL=C.UTF-8\n"), "{variables}");
    let search_path = variables.lines().find(|line| line.starts_with("PATH="));
    assert!(!search_path.unwrap().contains("user-bin"), "{variables}");
    assert_eq!(read_words(&target)[2], "--remove");
}

#[test]
fn the_prefix_of_a_program_is_the_folder_above_its_own() {
    let system = MadeUpSystem::new();
    system.add_user_program("conda", "exit 0");
    assert_eq!(
        system.offer(OwnerCommand::CondaClean),
        Err(NotOffered::NothingToDo)
    );
    let packages = system.in_root("pkgs");
    system.fill(&packages, 10);
    let target = system.offer_only(OwnerCommand::CondaClean);
    assert_eq!(
        read_words(&target)[0],
        format!("CONDA_PKGS_DIRS={}", packages.display())
    );
}
