use std::sync::Arc;

use deepwash_core::platform::Mounts;
use deepwash_core::scan::Walker;

use crate::exit::{Exit, Failure};

pub fn start_walker(threads: Option<usize>) -> Result<Arc<Walker>, Failure> {
    let mounts = Arc::new(load_mounts()?);
    let walker = Walker::new(threads, mounts);
    let walker = walker.map_err(|error| Failure::new(Exit::SomeFailed, error))?;
    Ok(Arc::new(walker))
}

pub fn load_mounts() -> Result<Mounts, Failure> {
    Mounts::load().map_err(|error| {
        let message = format!("the mounted filesystems cannot be listed: {error}. Try again");
        Failure::new(Exit::SomeFailed, message)
    })
}
