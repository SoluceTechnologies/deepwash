#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests break the journal inside their own temporary folder"
)]
mod fixtures;
mod history;
mod rotation;
mod writing;
