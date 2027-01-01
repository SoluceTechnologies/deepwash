#[cfg(target_os = "macos")]
mod macos;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "macos")]
pub use macos::{
    ALL_LISTING_ATTRIBUTES, AttributeSet, NAME_AND_TYPE_ATTRIBUTES, PassResult, run_listing_pass,
};
#[cfg(unix)]
pub use unix::{
    SizeCounter, add_link_outside_tree, make_readable, make_unreadable, read_own_processor_time,
    set_modification_time,
};
#[cfg(windows)]
pub use windows::{
    SizeCounter, add_link_outside_tree, make_readable, make_unreadable, read_own_processor_time,
    set_modification_time,
};
