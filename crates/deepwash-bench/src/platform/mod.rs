#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use unix::{
    SizeCounter, add_link_outside_tree, make_readable, make_unreadable, set_modification_time,
};
#[cfg(windows)]
pub use windows::{
    SizeCounter, add_link_outside_tree, make_readable, make_unreadable, set_modification_time,
};
