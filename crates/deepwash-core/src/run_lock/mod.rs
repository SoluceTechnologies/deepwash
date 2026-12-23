mod error;
mod lock;

pub use error::LockError;
pub use lock::{RunLock, lock};

#[cfg(test)]
mod tests;
