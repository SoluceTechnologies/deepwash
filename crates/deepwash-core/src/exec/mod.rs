mod apply;
mod engine;
mod own_files;
mod probe;
mod removal;
mod reveal;

#[cfg(test)]
pub(crate) use apply::tests::fixtures as apply_fixtures;
pub use apply::{ApplyContext, ApplyError, ApplyEvent, Report, apply};
pub use engine::{CurrentUses, EngineError, EngineOps, FoundImage, FoundVolume, ImageRemoval};
pub use own_files::OwnFileError;
pub(crate) use own_files::{number_file, replace_file, replace_private_file, rotate_files};
#[cfg(unix)]
pub(crate) use probe::is_ssh_trusted;
pub use probe::{ProbeError, Program, probe, probe_with_input};
pub(crate) use probe::{REPOSITORY_MARK, find_repository, read_other_programs};
use removal::{RemovalError, remove_path};
pub use reveal::{RevealError, can_reveal, reveal};
