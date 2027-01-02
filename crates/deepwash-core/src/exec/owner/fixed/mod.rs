mod run;
mod table;

pub(in crate::exec) use table::{DROP_PREPARED_POLICY, FixedCommand, PREPARE_POLICY, PUT_POLICY};

#[cfg(test)]
mod tests;
