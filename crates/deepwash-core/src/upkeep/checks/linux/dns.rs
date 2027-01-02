use crate::applications::NotLocal;
use crate::upkeep::answer::Answer;
use crate::upkeep::computer::Computer;

const MARK: &str = "run/systemd/resolve";

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    match computer.local.is_folder(&computer.root.join(MARK)) {
        Ok(true) => Answer::on_request(),
        Ok(false) | Err(NotLocal::Missing) => Answer::not_needed(
            "systemd-resolved does not run here, and Deepwash knows no other cache of names",
        ),
        Err(problem) => Answer::unknown(format!("The folder of systemd-resolved {problem}")),
    }
}
