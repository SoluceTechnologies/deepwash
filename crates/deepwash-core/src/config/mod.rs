mod add_keep;
mod error;
mod keep_list;
mod load;
mod parse;
mod settings;
mod spelling;

pub use add_keep::add_keep;
pub(crate) use add_keep::locate_lock_of_the_settings;
pub use error::ConfigError;
pub use load::{Loaded, load, locate_config_file};
pub use settings::{Config, ThemeChoice};

#[cfg(test)]
mod tests;
