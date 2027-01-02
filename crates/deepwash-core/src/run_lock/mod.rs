mod error;
mod file_lock;
mod lock;

pub use error::LockError;
pub(crate) use file_lock::wait_for_lock;
pub(crate) use lock::locate_lock;
pub use lock::{RunLock, lock};

#[cfg(test)]
mod tests;
