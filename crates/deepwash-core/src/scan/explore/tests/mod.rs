mod fixtures;
mod lists;
mod live;
mod places;
mod totals;
mod tree;

#[cfg(unix)]
mod limited_access;
#[cfg(target_os = "linux")]
mod raw_names;

#[cfg(windows)]
#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests mark a file of their own temporary folder for deletion, so that nobody can open it"
)]
mod kept_closed;
