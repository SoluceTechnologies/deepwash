mod clearance;
mod connected;
mod error;
mod image;
mod names;
mod object;
mod object_error;
mod operations;

pub use error::EngineError;
pub(super) use object::remove_object;
pub(super) use object_error::ObjectError;
pub use operations::{CurrentUses, EngineOps, FoundImage, FoundVolume, ImageRemoval};

#[cfg(test)]
pub mod tests;
