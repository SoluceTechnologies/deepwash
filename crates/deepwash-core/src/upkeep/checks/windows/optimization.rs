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
const NAMES_OF_WORK: [&str; 2] = ["defragmentation", "retrim"];
const ONLY_A_LOOK: &str = "analysis";

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    let answer = match computer.ask(&LAST_OPTIMIZATIONS) {
        Ok(answer) => answer,
        Err(problem) => return problem,
    };
    let events: Vec<(SystemTime, Work)> = answer
        .split(START_OF_AN_EVENT)
        .filter_map(read_event)
        .collect();
    let find_last = |work: Work| {
        let fitting = events.iter().filter(|(_, known)| *known == work);
        fitting.map(|(date, _)| *date).max()
    };
    let (last, last_unknown) = (find_last(Work::Done), find_last(Work::NotUnderstood));
    let was_done_lately = last.is_some_and(|last| !has_reached_age(last, computer.now, DAYS));
    if last_unknown > last && !was_done_lately {
        return Answer::unknown(
            "Windows wrote down what it did to the drives, but in words that Deepwash does not know, as in another language",
        );
    }
    let Some(last) = last else {
        return Answer::unknown(
            "Windows left no note about it, so it is not known when it was last done",
        );
    };
    if last > computer.now {
        return Answer::unknown(
            "The last time that it was done is in the future, so that date is wrong",
        );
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Work {
    Done,
    OnlyALook,
    NotUnderstood,
}

fn read_event(event: &str) -> Option<(SystemTime, Work)> {
    let written = event.split("SystemTime=").nth(1)?;
    let written = written.split(['\'', '"']).nth(1)?;
    let date = OffsetDateTime::parse(written, &Rfc3339).ok()?;
    let data = event.split("<Data>").nth(1).unwrap_or_default();
    let name = data.split('<').next().unwrap_or_default().trim();
    let is_one_of = |names: &[&str]| names.iter().any(|known| name.eq_ignore_ascii_case(known));
    let work = if is_one_of(&NAMES_OF_WORK) {
        Work::Done
    } else if is_one_of(&[ONLY_A_LOOK]) {
        Work::OnlyALook
    } else {
        Work::NotUnderstood
    };
    Some((date.into(), work))
}
