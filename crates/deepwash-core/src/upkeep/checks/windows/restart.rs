use crate::applications::RegistryView;
use crate::upkeep::answer::Answer;
use crate::upkeep::computer::Computer;

const MARK: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired";

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    match (computer.list_registry_values)(RegistryView::Machine64, MARK) {
        Ok(Some(_)) => Answer::needed("Windows Update waits for a restart"),
        Ok(None) => Answer::not_needed("Windows Update does not wait for a restart"),
        Err(error) => Answer::unknown(format!("What Windows Update says cannot be read: {error}")),
    }
}
