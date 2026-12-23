use super::linux::LINUX;
use super::macos::MACOS;
use super::windows::WINDOWS;
use crate::safety::system::System;

const NAMES_PROTECTED_ON_EVERY_SYSTEM: &[&str] = &[".ssh", ".gnupg", ".aws", "*.kdbx"];

const HOME_SUBTREES_ON_EVERY_SYSTEM: &[&str] = &[
    ".ssh",
    ".gnupg",
    ".aws",
    ".kube/config",
    ".docker/config.json",
    ".password-store",
];

const VARIABLES_ON_EVERY_SYSTEM: &[MovedFolder] = &[
    (".gnupg", "GNUPGHOME"),
    (".docker", "DOCKER_CONFIG"),
    (".password-store", "PASSWORD_STORE_DIR"),
    (".colima", "COLIMA_HOME"),
    (".lima", "LIMA_HOME"),
];

pub(super) const VARIABLES_NAMING_FILES: &[&str] = &[
    "KUBECONFIG",
    "AWS_SHARED_CREDENTIALS_FILE",
    "AWS_CONFIG_FILE",
];

pub(in crate::safety) type MovedFolder = (&'static str, &'static str);

pub(in crate::safety) struct Tables {
    pub folders_of_homes: &'static [&'static str],
    pub exact: &'static [&'static str],
    pub subtrees: &'static [&'static str],
    pub open_inside_subtrees: &'static [&'static str],
    pub administrator_homes: &'static [&'static str],
    pub home_subtrees: &'static [&'static str],
    pub names_protected_anywhere: &'static [&'static str],
    pub moved_by_variables: &'static [MovedFolder],
}

impl Tables {
    pub fn of(system: System) -> &'static Self {
        match system {
            System::Linux => &LINUX,
            System::MacOs => &MACOS,
            System::Windows => &WINDOWS,
        }
    }

    pub fn list_names_protected_anywhere(&self) -> Vec<&'static str> {
        [
            NAMES_PROTECTED_ON_EVERY_SYSTEM,
            self.names_protected_anywhere,
        ]
        .concat()
    }

    pub fn list_home_subtrees(&self) -> Vec<&'static str> {
        [HOME_SUBTREES_ON_EVERY_SYSTEM, self.home_subtrees].concat()
    }

    pub fn list_moved_folders(&self) -> Vec<MovedFolder> {
        [VARIABLES_ON_EVERY_SYSTEM, self.moved_by_variables].concat()
    }
}
