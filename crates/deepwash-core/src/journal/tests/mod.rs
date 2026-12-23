#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests break the journal inside their own temporary folder"
)]
mod fixtures;
mod history;
#[cfg(unix)]
mod links;
mod rotation;
mod writing;
