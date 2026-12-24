mod boundary;
mod error;
mod replace;
mod rotate;

pub use error::OwnFileError;
pub(crate) use replace::{replace_file, replace_private_file};
pub(crate) use rotate::{number_file, rotate_files};

#[cfg(test)]
mod tests;
