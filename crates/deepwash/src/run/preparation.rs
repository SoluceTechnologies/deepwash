use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;

use deepwash_core::model::{
    CancelToken, Filters, Plan, PlanRecorder, Provider, ProviderError, State, Tool,
};
use deepwash_core::providers::docker::Engine;
use deepwash_core::providers::rank_upkeep;
use deepwash_core::safety::{GateError, mark_refused_items};

use super::choice::{choose, note_what_stays};
use super::engines::EngineScan;
use super::order::put_biggest_groups_first;
use super::waiting::{CHECKS_AWAITED, PATIENCE, PROTECTED_FOLDERS_AWAITED, tell_when_slow};
use super::{Findings, Job, Observer, Work};
use crate::cli::{Global, ItemChoice};
use crate::exit::{Exit, Failure};
use crate::out::wording::Wording;
use crate::session::Session;

const RECORDER_THREAD: &str = "deepwash-recorder";

pub fn scan(
    work: &Work,
    may_remove: bool,
    cancel: &CancelToken,
    observer: &mut dyn Observer,
    findings: &mut Findings,
) -> Result<Vec<Engine>, Failure> {
    match work {
        Work::Folders { provider, .. } => {
            findings.plan = scan_folders(*provider, cancel, observer)?;
            Ok(Vec::new())
        }
        Work::Engines(search) => EngineScan {
            search,
            may_remove,
            cancel,
            observer,
            findings,
            problems_in_short: Vec::new(),
        }
        .run(),
    }
}

fn scan_folders(
    provider: &dyn Provider,
    cancel: &CancelToken,
    observer: &mut dyn Observer,
) -> Result<Plan, Failure> {
    let (sender, events) = mpsc::channel();
    let waits_for_programs = provider.tool() == Tool::Optimize;
    let record = move || {
        let mut plan = Plan::default();
        let mut recorder = PlanRecorder::default();
        let mut may_tell = waits_for_programs;
        loop {
            match events.recv_timeout(PATIENCE) {
                Ok(event) => {
                    observer.note_found(&event);
                    recorder.record(&mut plan, event);
                }
                Err(RecvTimeoutError::Timeout) if may_tell => {
                    observer.note_waiting(CHECKS_AWAITED);
                    may_tell = false;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return plan,
            }
        }
    };
    let mut plan = thread::scope(|scope| {
        let recorder = thread::Builder::new()
            .name(RECORDER_THREAD.into())
            .spawn_scoped(scope, record)
            .map_err(|error| {
                let message = format!("a thread could not be started: {error}. Try again");
                Failure::new(Exit::SomeFailed, message)
            })?;
        let outcome = provider.scan(cancel, &sender);
        drop(sender);
        let plan = recorder
            .join()
            .map_err(|_| Failure::new(Exit::SomeFailed, "the list could not be made. Try again"))?;
        outcome.map(|()| plan).map_err(explain)
    })?;
    if provider.tool() == Tool::Optimize {
        plan.items.sort_by_cached_key(rank_upkeep);
    } else {
        put_biggest_groups_first(&mut plan.items);
    }
    Ok(plan)
}

pub fn prepare(
    findings: &mut Findings,
    job: &Job,
    session: &Session,
    global: &Global,
    observer: &mut dyn Observer,
) -> Result<(), Failure> {
    if let Err(error) = ask_the_gate(&mut findings.plan, session, observer) {
        if global.may_remove() {
            return Err(Failure::refused(error));
        }
        findings
            .warnings
            .push(format!("--apply would be refused: {error}"));
    }
    let takes_everything = match &job.work {
        Work::Folders { .. } => false,
        Work::Engines(search) => search.options.all,
    };
    choose(findings, job.choice, job.filters, takes_everything)?;
    note_what_stays(findings);
    Ok(())
}

pub fn find_items(
    work: &Work,
    session: &Session,
    (choice, filters): (&ItemChoice, Filters),
    observer: &mut dyn Observer,
    cancel: &CancelToken,
) -> Result<(Vec<Engine>, Findings), Failure> {
    let mut findings = Findings {
        wording: work.choose_wording(),
        warnings: session.warnings.clone(),
        ..Findings::default()
    };
    let engines = scan(work, false, cancel, observer, &mut findings)?;
    if let Err(error) = ask_the_gate(&mut findings.plan, session, observer) {
        findings
            .warnings
            .insert(0, explain_that_nothing_may_go(&error, findings.wording));
        findings.is_nothing_removable = true;
        for item in &mut findings.plan.items {
            item.state = State::Protected(format!(
                "{} for now",
                findings.wording.say_what_is_impossible()
            ));
        }
    }
    choose(&mut findings, choice, filters, false)?;
    Ok((engines, findings))
}

fn ask_the_gate(
    plan: &mut Plan,
    session: &Session,
    observer: &mut dyn Observer,
) -> Result<(), GateError> {
    tell_when_slow(observer, PROTECTED_FOLDERS_AWAITED, || {
        mark_refused_items(plan, &session.dirs, &session.loaded)
    })
}

fn explain_that_nothing_may_go(error: &GateError, wording: Wording) -> String {
    let nothing_may_go = wording.say_what_is_impossible();
    match error {
        GateError::BrokenConfig { message } => {
            let first_line = message.lines().next().unwrap_or_default();
            let cause = first_line.trim_end_matches('.');
            format!(
                "the settings cannot be used, so {nothing_may_go}: {cause}. 'deepwash config' says more"
            )
        }
        _ => format!("{error}. Until then, {nothing_may_go} for now"),
    }
}

fn explain(error: ProviderError) -> Failure {
    let exit = match error {
        ProviderError::Unavailable { .. } => Exit::Unavailable,
        ProviderError::Refused(_) => Exit::Refused,
        ProviderError::Cancelled => Exit::Cancelled,
        _ => Exit::SomeFailed,
    };
    Failure::new(exit, error)
}
