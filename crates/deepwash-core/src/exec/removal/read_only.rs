#[derive(Debug, PartialEq, Eq)]
pub enum AfterDenial {
    ClearReadOnly,
    LeaveSharedFile,
    Report,
}

pub fn choose_after_denial(is_read_only: bool, links: Option<u64>) -> AfterDenial {
    match (is_read_only, links) {
        (false, _) => AfterDenial::Report,
        (true, Some(1)) => AfterDenial::ClearReadOnly,
        (true, _) => AfterDenial::LeaveSharedFile,
    }
}

#[cfg(test)]
mod tests;
