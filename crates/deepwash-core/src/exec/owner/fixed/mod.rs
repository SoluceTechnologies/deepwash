mod run;
mod table;

pub(in crate::exec) use table::{
    DROP_PREPARED_POLICY, FixedCommand, PREPARE_POLICY, PUT_POLICY, REMOVE_CARGO_PACKAGE,
    REMOVE_DEBIAN_PACKAGE,
};

#[cfg(test)]
mod tests;
