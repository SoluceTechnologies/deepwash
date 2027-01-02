use crate::exec::{FAILED_SERVICES, FAILED_SERVICES_OF_THE_USER, Question};
use crate::upkeep::answer::{Answer, Search, count_things};
use crate::upkeep::computer::Computer;

pub(super) const WITHOUT_SYSTEMD: &str =
    "This computer does not use systemd, the only manager of services that Deepwash asks";

const SERVICES_OF_A_PERSON: &str =
    "Deepwash runs as root, and looks at the services of a person only from their own account";

pub(in crate::upkeep) fn check_system(computer: &Computer) -> Answer {
    check(computer, &FAILED_SERVICES)
}

pub(in crate::upkeep) fn check_user(computer: &Computer) -> Answer {
    if computer.is_administrator {
        return Answer::does_not_apply(SERVICES_OF_A_PERSON);
    }
    check(computer, &FAILED_SERVICES_OF_THE_USER)
}

fn check(computer: &Computer, question: &Question) -> Answer {
    if !computer.is_started_with_systemd() {
        return Answer::does_not_apply(WITHOUT_SYSTEMD);
    }
    let answer = match computer.ask(question) {
        Ok(answer) => answer,
        Err(problem) => return problem,
    };
    let mut search = Search::default();
    for line in answer.lines().filter(|line| !line.trim().is_empty()) {
        match read_failed_unit(line) {
            Some(name) => search.found.push(name.to_string()),
            None => search.doubts.push("a line of systemctl".into()),
        }
    }
    let describe = |count| {
        format!(
            "{} failed",
            count_things(count, "service has", "services have")
        )
    };
    search.judge(describe, "No service has failed")
}

fn read_failed_unit(line: &str) -> Option<&str> {
    let mut columns = line.split_whitespace();
    let (name, _load, state) = (columns.next()?, columns.next()?, columns.next()?);
    (name.contains('.') && state == "failed").then_some(name)
}
