mod clearance;
mod connected;
mod error;
mod image;
mod names;
mod object;
mod operations;

pub use error::EngineError;
pub(super) use object::{ObjectError, remove_object};
pub use operations::{CurrentUses, EngineOps, FoundImage, FoundVolume, ImageRemoval};

#[cfg(test)]
pub mod tests;
