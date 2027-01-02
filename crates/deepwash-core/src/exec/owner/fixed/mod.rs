mod run;
mod table;

pub(in crate::exec) use table::{FixedCommand, REMOVE_CARGO_PACKAGE, REMOVE_DEBIAN_PACKAGE};

#[cfg(test)]
mod tests;
