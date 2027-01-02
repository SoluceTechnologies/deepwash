use std::time::SystemTime;

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::exec::LAST_OPTIMIZATIONS;
use crate::units::has_reached_age;
use crate::upkeep::answer::Answer;
use crate::upkeep::computer::Computer;

const DAYS: u32 = 30;
const DAYS_UNTIL_THE_NEXT_WEEKLY_RUN: u32 = 7;
const START_OF_AN_EVENT: &str = "<Event ";
const ONLY_A_LOOK: &str = "analysis";

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    let answer = match computer.ask(&LAST_OPTIMIZATIONS) {
        Ok(answer) => answer,
        Err(problem) => return problem,
    };
    let dates = answer.split(START_OF_AN_EVENT).filter_map(read_date);
    let Some(last) = dates.max() else {
        return Answer::unknown("The event log of Windows names no optimisation of a drive");
    };
    if last > computer.now {
        return Answer::unknown("The last optimisation has a date in the future");
    }
    if !has_reached_age(last, computer.now, DAYS) {
        return Answer::not_needed("Windows optimised a drive in the last 30 days");
    }
    if has_reached_age(last, computer.now, DAYS + DAYS_UNTIL_THE_NEXT_WEEKLY_RUN) {
        return Answer::needed("Windows optimised no drive for more than 37 days");
    }
    Answer::unknown(
        "The last optimisation is a little older than 30 days. Windows treats solid-state drives once a month, so it may still do it by itself",
    )
}

fn read_date(event: &str) -> Option<SystemTime> {
    let data = event.split("<Data>").nth(1).unwrap_or_default();
    if data.starts_with(ONLY_A_LOOK) {
        return None;
    }
    let written = event.split("SystemTime=").nth(1)?;
    let written = written.split(['\'', '"']).nth(1)?;
    OffsetDateTime::parse(written, &Rfc3339)
        .ok()
        .map(SystemTime::from)
}
