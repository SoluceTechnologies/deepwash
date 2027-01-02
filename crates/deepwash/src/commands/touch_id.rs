use deepwash_core::exec::{
    OwnerTools, PolicyChange, TouchId, TouchIdError, change_touch_id, plan_touch_id, read_touch_id,
};
use deepwash_core::model::CancelToken;
use deepwash_core::platform::is_root_user;
use deepwash_core::run_lock::lock;

use crate::cli::{Global, TouchIdAction};
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::out::json::describe_touch_id_as_document;
use crate::out::text::{Painter, describe_touch_id};
use crate::run::{Agreement, ask, ask_for_rights_in_text, say_why_commands_need_it, show_list};
use crate::session::Session;

const NOT_CHANGED: &str = "Nothing was changed.\n";
const DONE: &str =
    "Done. Open another terminal and try 'sudo -v' there before you close this one.\n";

pub struct TouchIdReport {
    pub state: TouchId,
    pub change: Option<PolicyChange>,
    pub is_changed: bool,
}

pub fn touch_id(
    action: TouchIdAction,
    global: &Global,
    cancel: &CancelToken,
    console: &mut Console,
) -> Result<Exit, Failure> {
    let tools = OwnerTools::of_this_computer();
    let state = read_touch_id(&tools).map_err(explain)?;
    if is_root_user() {
        return Err(Failure::refused(
            "'touchid' does not run as the administrator: it asks sudo itself, and checks that sudo still works for your account. Run the same command from your own account",
        ));
    }
    let session = Session::open()?;
    let change = match action {
        TouchIdAction::Status => None,
        TouchIdAction::Enable => plan_touch_id(&tools, &session.dirs, true).map_err(explain)?,
        TouchIdAction::Disable => plan_touch_id(&tools, &session.dirs, false).map_err(explain)?,
    };
    let mut report = TouchIdReport {
        state,
        change,
        is_changed: false,
    };
    let describe = |painter: Painter| describe_touch_id(&report, painter);
    let Some(change) = report.change.as_ref().filter(|_| global.may_remove()) else {
        let mut text = describe(console.painter);
        if report.change.is_some() {
            text.push_str(say_why_nothing_changed(global));
        }
        return Ok(deliver(&report, &text, global, console));
    };
    let _lock = lock(&session.dirs).map_err(Failure::refused)?;
    let read_answer = console.read_answer.filter(|_| !global.yes);
    show_list(console, &describe, read_answer.is_some())?;
    if let Some(read_answer) = read_answer
        && !ask(
            console,
            read_answer,
            "Write this file? [y/N] ",
            &Agreement::YesOrNo,
        )?
    {
        console.tell(NOT_CHANGED);
        return Ok(deliver(&report, "", global, console));
    }
    let tools = if console.read_answer.is_some() {
        let reason = say_why_commands_need_it(change.commands.iter().map(String::as_str));
        ask_for_rights_in_text(&reason, cancel, console)
    } else {
        tools
    };
    if cancel.is_cancelled() {
        return Err(Failure::new(Exit::Cancelled, "the change was cancelled"));
    }
    change_touch_id(&tools, &session.dirs, change).map_err(explain)?;
    report.is_changed = true;
    report.state = read_touch_id(&tools).unwrap_or(state);
    Ok(deliver(&report, DONE, global, console))
}

fn deliver(report: &TouchIdReport, text: &str, global: &Global, console: &mut Console) -> Exit {
    if console.writes_json {
        let document = describe_touch_id_as_document(report, global);
        return console.deliver_document(&document, Exit::Success);
    }
    console.deliver(text, Exit::Success)
}

fn say_why_nothing_changed(global: &Global) -> &'static str {
    if global.apply {
        "Nothing was changed, because --dry-run wins over --apply.\n"
    } else {
        "Nothing was changed. Use --apply to write this file.\n"
    }
}

fn explain(error: TouchIdError) -> Failure {
    let exit = match error {
        TouchIdError::OtherSystem | TouchIdError::NotOffered { .. } => Exit::Unavailable,
        TouchIdError::Unusable { .. }
        | TouchIdError::NotOurs { .. }
        | TouchIdError::Changed { .. } => Exit::Refused,
        TouchIdError::NotPrepared(_)
        | TouchIdError::NothingChanged { .. }
        | TouchIdError::TakenBack { .. }
        | TouchIdError::NotTakenBack { .. } => Exit::SomeFailed,
    };
    Failure::new(exit, error)
}
