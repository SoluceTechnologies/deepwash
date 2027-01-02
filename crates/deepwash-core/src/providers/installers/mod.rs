mod archive;
mod folders;
mod guard;
mod integrated;
mod item;
mod objection;
mod provider;
mod reading;
mod signature;
mod survey;
mod windows_program;

pub use folders::list_download_folders;
pub use guard::InstallerGuard;
pub use item::HOW_TO_REMOVE_FOR_GOOD;
pub use provider::Installers;
pub use survey::LEAST_AGE_DAYS;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests build download folders and installers in their own temporary folders"
)]
mod tests;
