mod boundary;
mod error;
mod replace;

pub use error::OwnFileError;
pub(crate) use replace::replace_file;

#[cfg(test)]
mod tests;
