use std::io;
use std::time::Instant;

use deepwash_core::exec::OwnerTools;
use deepwash_core::model::{CancelToken, Filters, Provider, Tool};
use deepwash_core::providers::docker::Engine;
use deepwash_core::providers::{ANSWER, find_upkeep_detail};

use super::confirmation::{ask, show_list};
use super::engines::EngineSearch;
use super::fates::advise_to_apply;
use super::journal::open_journal;
use super::lock::take_lock;
use super::make_guard::MakeGuard;
use super::preparation::{prepare, scan};
use super::question::write_question;
use super::removal::{Removal, remove};
use super::rights::{ask_for_rights_in_text, needs_a_password, say_why_a_password_is_asked};
use super::verdict::judge;
use super::{Agreement, Fates, Findings};
use crate::cli::{Global, ItemChoice};
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::out::json::describe_run;
use crate::out::text::{Painter, describe_plan, describe_report};
use crate::out::way_out::WayOut;
use crate::session::Session;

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

impl Work<'_> {
    pub fn find_tool(&self) -> Tool {
        match self {
            Self::Folders { provider, .. } => provider.tool(),
            Self::Engines(_) => Tool::Docker,
        }
    }

    pub fn choose_way_out(&self) -> WayOut {
        WayOut::of(self.find_tool())
    }
}

pub fn run_headless(job: &Job, session: &Session, global: &Global, console: &mut Console) -> Exit {
    let mut findings = Findings {
        way_out: job.work.choose_way_out(),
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
            console.deliver(&describe_report(report, way_out, console.painter), judged)
        }
        (Ok(()), _) => judged,
    };
    if let Err(failure) = &outcome {
        console.report(failure, findings.way_out);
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
    let way_out = findings.way_out;
    let mut text = describe_plan(findings, console.painter);
    let is_empty = findings.plan.items.is_empty() && findings.plan.hidden.is_empty();
    let is_explained = !findings.plan.notes.is_empty();
    if is_empty && job.searches_a_given_path && !is_explained {
        text.push_str(ADVICE_ABOUT_THE_PATH);
    }
    text.push_str(if global.apply {
        way_out.say_that_a_dry_run_wins()
    } else if findings.count_ticked() == 0 {
        way_out.say_that_nothing_is_ticked()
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
        let question = write_question(
            findings,
            &job.agreement,
            opened.problem.as_deref(),
            console.message_painter,
        );
        if !ask(console, read_answer, &question, &job.agreement)? {
            console.tell(&format!("{}\n", findings.way_out.say_that_nothing_went()));
            return Ok(());
        }
    }
    if !console.writes_json {
        let _ = console.show("\n");
    }
    let is_somebody_there = console.read_answer.is_some();
    let owner_tools = if is_somebody_there && needs_a_password(findings) {
        ask_for_rights_in_text(&say_why_a_password_is_asked(findings), job.cancel, console)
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
            text.push_str(findings.way_out.say_that_nothing_is_ticked());
        }
        text
    };
    show_list(console, &describe, will_ask && !has_nothing_to_remove)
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
    let needless = findings.plan.items.iter();
    let needless = needless.filter(|item| findings.needless_choices.contains(&item.id));
    for item in needless {
        let answer = find_upkeep_detail(item, ANSWER).unwrap_or_default();
        console.tell(&format!("'{}': nothing to do. {answer}.\n", item.id));
    }
    console.detail(&format!(
        "{} items found in {:.3} s",
        findings.plan.items.len() + findings.plan.hidden.len(),
        started.elapsed().as_secs_f64()
    ));
    Ok(engines)
}
