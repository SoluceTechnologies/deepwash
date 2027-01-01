use super::Findings;
use crate::exit::Exit;

pub fn judge(findings: &Findings, is_cancelled: bool) -> Exit {
    let report = findings.report.clone().unwrap_or_default();
    let refused = report.skipped > 0 || !findings.refused_choices.is_empty();
    let is_chosen_accepted = match findings.report {
        Some(_) => report.removed > 0 || report.trashed > 0,
        None => findings.count_ticked() > 0,
    };
    if is_cancelled || report.cancelled {
        Exit::Cancelled
    } else if report.failed > 0 || report.journal_failure.is_some() {
        Exit::SomeFailed
    } else if refused && !is_chosen_accepted {
        Exit::Refused
    } else {
        Exit::Success
    }
}
