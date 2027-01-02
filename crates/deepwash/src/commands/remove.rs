use deepwash_core::config::load;
use deepwash_core::exec::{
    OwnProgram, OwnRemoval, OwnRemovalError, OwnerTools, Step, plan_own_removal, remove_deepwash,
};
use deepwash_core::model::CancelToken;
use deepwash_core::platform::{Dirs, is_elevated_by_sudo, is_root_user};
use deepwash_core::run_lock::lock;
use deepwash_core::safety::Gate;

use crate::cli::{Global, RemoveArgs};
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::out::json::describe_own_removal_as_document;
use crate::out::text::{
    Painter, describe_own_removal, describe_steps, write_question_about_deepwash,
};
use crate::run::{
    Agreement, PROTECTED_FOLDERS_AWAITED, ask, ask_for_rights_in_text, say_why_commands_need_it,
    show_list, tell_when_slow,
};
use crate::session::Session;

const NOT_REMOVED: &str = "Nothing was removed.\n";

pub struct RemoveReport {
    pub shown: OwnRemoval,
    pub is_root: bool,
    pub steps: Option<Vec<Step>>,
}

pub fn remove(
    arguments: RemoveArgs,
    global: &Global,
    cancel: &CancelToken,
    console: &mut Console,
) -> Result<Exit, Failure> {
    if is_elevated_by_sudo() {
        return Err(Failure::refused(
            "'remove' does not run with sudo, because it removes the files of your own account. Run the same command without sudo: it asks for the password when the program needs it",
        ));
    }
    let dirs = Session::open()?.dirs;
    let tools = OwnerTools::of_this_computer();
    let find = |console: &mut Console| {
        let gate = open_gate(&dirs, console)?;
        let shown = plan_own_removal(&dirs, &gate, &tools, arguments.keep_settings, cancel);
        shown.map_err(explain).map(|shown| RemoveReport {
            shown,
            is_root: is_root_user(),
            steps: None,
        })
    };
    let report = find(console)?;
    if !global.may_remove() {
        let mut text = describe_own_removal(&report, console.painter);
        text.push_str(say_why_nothing_went(global));
        return Ok(deliver(&report, &text, Exit::Success, global, console));
    }
    if report.shown.has_nothing_to_remove() {
        let text = describe_own_removal(&report, console.painter);
        return Ok(deliver(
            &report,
            &format!("{text}{NOT_REMOVED}"),
            Exit::Success,
            global,
            console,
        ));
    }
    let held = lock(&dirs).map_err(Failure::refused)?;
    let mut report = find(console)?;
    let read_answer = console.read_answer.filter(|_| !global.yes);
    let describe = |painter: Painter| describe_own_removal(&report, painter);
    show_list(console, &describe, read_answer.is_some())?;
    if let Some(read_answer) = read_answer
        && !ask(
            console,
            read_answer,
            &write_question_about_deepwash(&report),
            &Agreement::YesOrNo,
        )?
    {
        console.tell(NOT_REMOVED);
        return Ok(deliver(&report, "", Exit::Success, global, console));
    }
    let tools = match &report.shown.program {
        OwnProgram::Package {
            command,
            needs_password: true,
            ..
        } if console.read_answer.is_some() => {
            let reason = say_why_commands_need_it([command.as_str()].into_iter());
            ask_for_rights_in_text(&reason, cancel, console)
        }
        _ => tools.clone(),
    };
    if cancel.is_cancelled() {
        return Err(Failure::new(Exit::Cancelled, "the run was cancelled"));
    }
    let gate = open_gate(&dirs, console)?;
    let steps = remove_deepwash(&report.shown, &dirs, &gate, &tools, held, cancel);
    let steps = steps.map_err(explain)?;
    let exit = judge(&steps, cancel);
    report.steps = Some(steps);
    let text = describe_steps(&report, console.painter);
    Ok(deliver(&report, &text, exit, global, console))
}

fn open_gate(dirs: &Dirs, console: &mut Console) -> Result<Gate, Failure> {
    let open = || Gate::new(dirs, &load(dirs));
    tell_when_slow(console, PROTECTED_FOLDERS_AWAITED, open).map_err(Failure::refused)
}

fn judge(steps: &[Step], cancel: &CancelToken) -> Exit {
    let has_a_problem = steps.iter().any(|step| step.problem.is_some());
    match has_a_problem {
        _ if cancel.is_cancelled() => Exit::Cancelled,
        true => Exit::SomeFailed,
        false => Exit::Success,
    }
}

fn deliver(
    report: &RemoveReport,
    text: &str,
    exit: Exit,
    global: &Global,
    console: &mut Console,
) -> Exit {
    if console.writes_json {
        let document = describe_own_removal_as_document(report, global, exit);
        return console.deliver_document(&document, exit);
    }
    console.deliver(text, exit)
}

fn say_why_nothing_went(global: &Global) -> &'static str {
    if global.apply {
        "Nothing was removed, because --dry-run wins over --apply.\n"
    } else {
        "Nothing was removed. Use --apply to remove.\n"
    }
}

fn explain(error: OwnRemovalError) -> Failure {
    let exit = match error {
        OwnRemovalError::BuildFolder { .. } | OwnRemovalError::Changed => Exit::Refused,
        OwnRemovalError::NoRights { .. } => Exit::SomeFailed,
    };
    Failure::new(exit, error)
}
