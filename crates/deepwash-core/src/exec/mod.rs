mod apply;
mod engine;
mod own_files;
mod own_program;
mod owner;
mod probe;
mod removal;
mod reveal;
mod trash;

#[cfg(all(test, target_os = "macos"))]
pub(crate) use apply::tests::analyzed as analyzed_fixtures;
#[cfg(test)]
pub(crate) use apply::tests::fixtures as apply_fixtures;
#[cfg(all(test, target_os = "linux"))]
pub(crate) use apply::tests::namespace;
pub use apply::{ApplyContext, ApplyError, ApplyEvent, Report, StillThere, apply};
pub use engine::{CurrentUses, EngineError, EngineOps, FoundImage, FoundVolume, ImageRemoval};
pub use own_files::{OwnFile, OwnFileError, OwnFileKind, Staying};
pub(crate) use own_files::{number_file, replace_file, replace_private_file, rotate_files};
pub use own_program::{
    Advice, InstallSource, InstalledProgram, OwnProgram, OwnRemoval, OwnRemovalError, Step,
    find_installed_program, plan_own_removal, remove_deepwash,
};
#[cfg(all(test, target_os = "linux"))]
pub(crate) use owner::entries_fixtures;
#[cfg(all(test, target_os = "linux"))]
pub(crate) use owner::tests::fixtures as owner_fixtures;
pub use owner::{
    Emptied, EntryAnswer, OwnerRow, OwnerTools, RightsError, find_owner_row, list_commands_at_work,
    remove_as_the_administrator, write_an_uninstaller, write_with_variables,
};
pub(crate) use owner::{
    NoRemoval, NotOffered, OwnerFolders, OwnerOffer, Wanted, accepts_values_of,
    fits_what_was_shown, opens_system_folder,
};
#[cfg(unix)]
pub(crate) use probe::is_ssh_trusted;
pub(crate) use probe::{
    DAMAGED_PROPERTY_LISTS, DEBIAN_FILES, DEBIAN_OWNERS, DEBIAN_PACKAGES,
    DEBIAN_PACKAGES_CHOSEN_BY_HAND, FAILED_SERVICES, FAILED_SERVICES_OF_THE_USER,
    LAST_OPTIMIZATIONS, LAST_USE, PACMAN_FILES, PACMAN_OWNER_OF_ONE_FILE, PACMAN_OWNERS,
    PACMAN_PACKAGES, Question, RPM_FILES, RPM_OWNERS, RPM_PACKAGES, SNAPS, TRIM_TIMER,
    UNNEEDED_DEBIAN_PACKAGES, UNNEEDED_DEBIAN_PACKAGES_FOR_AN_ADMINISTRATOR,
    UNNEEDED_PACMAN_PACKAGES, ask, has_packages_of_rpm,
};
pub use probe::{
    NoAnswer, ProbeError, Program, ask_for_the_newest_version, probe, probe_with_input,
};
pub(crate) use probe::{REPOSITORY_MARK, read_other_programs};
#[cfg(windows)]
use removal::OpenItem;
use removal::{RemovalError, remove_path};
pub use reveal::{RevealError, can_reveal, reveal};
pub(crate) use trash::Trash;
use trash::TrashError;
pub use trash::explain_missing_trash;
