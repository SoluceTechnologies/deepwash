use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::applications::Application;
use crate::applications::machine::Machine;
use crate::exec::LAST_USE;
use crate::parallel::share_between_threads;
use crate::scan::locking::lock;

const QUESTIONS_AT_ONCE: usize = 8;
const UNIVERSAL_TIME: &str = " +0000";
const FIRST_DAY_OF_THE_SYSTEM: Duration = Duration::from_secs(978_307_200);

pub(super) fn add_last_uses(machine: &Machine, applications: &mut [Application]) {
    let now = SystemTime::now();
    let answers = Mutex::new(vec![None; applications.len()]);
    let look = |position: usize, application: &Application| {
        let place = application.place.as_ref();
        let answer = place.and_then(|place| (machine.ask)(&LAST_USE, &[place.as_os_str()]).ok());
        let date = answer.and_then(|answer| read_last_use(&answer, now));
        lock(&answers)[position] = date;
    };
    share_between_threads(applications, QUESTIONS_AT_ONCE, "last use", &look);
    let answers = lock(&answers);
    for (application, last_used) in applications.iter_mut().zip(answers.iter()) {
        application.last_used = *last_used;
    }
}

pub(super) fn read_last_use(answer: &[u8], now: SystemTime) -> Option<SystemTime> {
    let written = std::str::from_utf8(answer).ok()?;
    let written = written
        .trim_matches(['\0', '\n'])
        .strip_suffix(UNIVERSAL_TIME)?;
    let date = OffsetDateTime::parse(&format!("{}Z", written.replace(' ', "T")), &Rfc3339).ok()?;
    let seconds = u64::try_from(date.unix_timestamp()).ok()?;
    let date = UNIX_EPOCH.checked_add(Duration::from_secs(seconds))?;
    let first_day = UNIX_EPOCH + FIRST_DAY_OF_THE_SYSTEM;
    (first_day..=now).contains(&date).then_some(date)
}
