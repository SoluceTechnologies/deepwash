use std::io;
use std::time::Instant;

use deepwash_core::exec::OwnerTools;
use deepwash_core::model::{CancelToken, Filters, Provider};
use deepwash_core::providers::docker::Engine;

use super::engines::EngineSearch;
use super::fates::advise_to_apply;
use super::journal::open_journal;
use super::lock::take_lock;
use super::make_guard::MakeGuard;
use super::preparation::{prepare, scan};
use super::question::write_question;
use super::removal::{Removal, remove};
use super::rights::{ask_for_rights_in_text, needs_a_password};
use super::verdict::judge;
use super::{Agreement, Fates, Findings, WayOut};
use crate::cli::{Global, ItemChoice};
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::out::json::describe_run;
use crate::out::text::{Painter, describe_plan, describe_report};
use crate::session::Session;

const NOTHING_TICKED: &str = "Nothing was removed, because no item is selected.\n";

const ADVICE_ABOUT_THE_PATH: &str =
    "If that path is build output itself, give the folder of the project instead.\n";

pub struct Job<'a> {
    pub command: &'static str,
    pub work: Work<'a>,
    pub agreement: Agreement,
    pub cancel: &'a CancelToken,
    pub choice: &'a ItemChoice,
    pub filters: Filters,
    pub searches_a_given_path: bool,
}

pub enum Work<'a> {
    Folders {
        provider: &'a dyn Provider,
        guards: &'a dyn MakeGuard,
    },
    Engines(EngineSearch),
}

pub fn run_headless(job: &Job, session: &Session, global: &Global, console: &mut Console) -> Exit {
    let mut findings = Findings {
        warnings: session.warnings.clone(),
        ..Findings::default()
    };
    let outcome = if global.may_remove() {
        remove_what_is_ticked(job, session, global, console, &mut findings)
    } else {
        show_what_would_go(job, session, global, console, &mut findings)
    };
    let judged = judge(&findings, job.cancel.is_cancelled());
    let exit = match (&outcome, &findings.report) {
        (Err(failure), _) => failure.exit,
        (Ok(()), Some(report)) if !console.writes_json => {
            let way_out = Fates::read(&findings).choose_way_out();
            let text = describe_report(report, way_out == WayOut::ToTheTrash, console.painter);
            console.deliver(&text, judged)
        }
        (Ok(()), _) => judged,
    };
    if let Err(failure) = &outcome {
        console.report(failure);
    }
    if !console.writes_json {
        return exit;
    }
    let document = describe_run(job.command, global, &findings, outcome.err(), exit);
    console.deliver_document(&document, exit)
}

fn show_what_would_go(
    job: &Job,
    session: &Session,
    global: &Global,
    console: &mut Console,
    findings: &mut Findings,
) -> Result<(), Failure> {
    find_items(job, session, global, console, findings)?;
    if console.writes_json {
        return Ok(());
    }
    let mut text = describe_plan(findings, console.painter);
    let is_empty = findings.plan.items.is_empty() && findings.plan.hidden.is_empty();
    if is_empty && job.searches_a_given_path {
        text.push_str(ADVICE_ABOUT_THE_PATH);
    }
    text.push_str(if global.apply {
        "Nothing was removed, because --dry-run wins over --apply.\n"
    } else if findings.count_ticked() == 0 {
        NOTHING_TICKED
    } else {
        advise_to_apply(findings)
    });
    match console.show(&text) {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => Err(Failure::new(
            Exit::SomeFailed,
            format!("the list cannot be written: {error}"),
        )),
        _ => Ok(()),
    }
}

fn remove_what_is_ticked(
    job: &Job,
    session: &Session,
    global: &Global,
    console: &mut Console,
    findings: &mut Findings,
) -> Result<(), Failure> {
    let must_ask = job.agreement != Agreement::Given;
    let read_answer = console.read_answer.filter(|_| must_ask);
    let taken = take_lock(&session.dirs, global.no_journal)?;
    let mut opened = open_journal(
        &session.dirs,
        &taken,
        global.no_journal,
        read_answer.is_some(),
    )?;
    if let Some(problem) = &opened.problem {
        findings.warnings.push(problem.clone());
    }
    let engines = find_items(job, session, global, console, findings)?;
    show_preview(console, findings, read_answer.is_some())?;
    if findings.count_ticked() == 0 {
        return Ok(());
    }
    if let Some(read_answer) = read_answer {
        (console.forget_typed_input)().map_err(refuse_earlier_answers)?;
        let question = write_question(
            findings,
            &job.agreement,
            opened.problem.as_deref(),
            console.message_painter,
        );
        console.ask(&question).map_err(refuse_unseen)?;
        if !read_answer().is_ok_and(|answer| job.agreement.is_reached_by(&answer)) {
            console.tell("Nothing was removed.\n");
            return Ok(());
        }
    }
    if !console.writes_json {
        let _ = console.show("\n");
    }
    let is_somebody_there = console.read_answer.is_some();
    let owner_tools = if is_somebody_there && needs_a_password(findings) {
        ask_for_rights_in_text(findings, job.cancel, console)
    } else {
        let mut tools = OwnerTools::of_this_computer();
        if !is_somebody_there {
            tools.expect_nobody();
        }
        tools
    };
    let removal = Removal {
        session,
        owner_tools: &owner_tools,
        cancel: job.cancel,
        journal: &mut opened.journal,
        goes_on_without_journal: global.no_journal,
        observer: console,
    };
    let done = remove(&job.work, findings, &engines, removal)?;
    if let Some(reason) = &done.report.journal_turned_off {
        let warning = say_history_is_incomplete(reason);
        console.warn(&warning);
        findings.warnings.push(warning);
    }
    findings.report = Some(done.report);
    findings.results = done.results;
    Ok(())
}

pub fn say_history_is_incomplete(reason: &str) -> String {
    format!("the history of this run is incomplete: {reason}")
}

fn show_preview(console: &mut Console, findings: &Findings, will_ask: bool) -> Result<(), Failure> {
    let has_nothing_to_remove = findings.count_ticked() == 0;
    let describe = |painter: Painter| {
        let mut text = describe_plan(findings, painter);
        if has_nothing_to_remove {
            text.push_str(NOTHING_TICKED);
        }
        text
    };
    if !console.writes_json {
        let text = describe(console.painter);
        console.show(&text).map_err(refuse_unseen)?;
    }
    let is_seen = !console.writes_json && console.are_results_on_screen;
    if will_ask && !is_seen && !has_nothing_to_remove {
        let text = describe(Painter::plain());
        console.ask(&text).map_err(refuse_unseen)?;
    }
    Ok(())
}

fn refuse_earlier_answers(error: io::Error) -> Failure {
    Failure::refused(format!(
        "what was typed before the question cannot be put aside: {error}. Try again, or add --yes to remove without a question"
    ))
}

fn refuse_unseen(error: io::Error) -> Failure {
    Failure::refused(format!(
        "what would be removed cannot be shown: {error}. Run the command again where its output can be read"
    ))
}

fn find_items(
    job: &Job,
    session: &Session,
    global: &Global,
    console: &mut Console,
    findings: &mut Findings,
) -> Result<Vec<Engine>, Failure> {
    let started = Instant::now();
    let engines = scan(
        &job.work,
        global.may_remove(),
        job.cancel,
        console,
        findings,
    )?;
    let outcome = prepare(findings, job, session, global, console);
    for warning in &findings.warnings {
        console.warn(warning);
    }
    outcome?;
    for refused in &findings.refused_choices {
        console.warn(&format!(
            "'{}' is not selected: {}",
            refused.id, refused.reason
        ));
    }
    console.detail(&format!(
        "{} items found in {:.3} s",
        findings.plan.items.len() + findings.plan.hidden.len(),
        started.elapsed().as_secs_f64()
    ));
    Ok(engines)
}
