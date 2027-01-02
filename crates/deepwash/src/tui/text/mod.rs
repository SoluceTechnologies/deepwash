mod dashboard;
mod explorer;
mod help;
mod ways_out;

pub use dashboard::*;
pub use explorer::*;
pub use help::list_help;
pub use ways_out::{
    name_the_act, name_the_removal, say_enter_does_not_count, say_how_it_stops,
    say_what_happens_now, say_what_will_happen, say_which_keys,
};

use super::list::{ChangedTicks, Sort, TickedMany};
use crate::out::way_out::WayOut;
use crate::out::words::say_count;
pub use crate::run::LEFT_AT_ONCE;

pub const NAME: &str = "deepwash";
pub const WORKING: &str = "...";
pub const LOOKING: &str = "looking,";
pub const TOO_FAST: &str =
    "That key came too soon to count, or was held down. Read this page, then press it again.";
pub const KEY_LEFT_OUT: &str =
    "Deepwash stood still for a moment, so that key did not count. Press it again.";
pub const NO_KEEP_LIST_FOR_OBJECTS: &str = "The keep list holds folders only, not containers, images or volumes. Leave the item unselected, or start with 'deepwash docker --exclude IDENTIFIER'.";
pub const NO_KEEP_LIST_FOR_TASKS: &str =
    "The keep list holds folders only, and this task is about none. Leave it unselected.";
pub const ABOUT_THE_OVERVIEW: &str = "what each tool could free";
pub const ABOUT_HISTORY: &str = "what the previous runs did, in UTC";
pub const OPEN_A_TOOL_TO_TICK: &str = "Enter opens the tool. Its list is where items are selected.";
pub const NOTHING_GOES_UNCONFIRMED: &str = "Nothing is removed before you review and confirm it.";
pub const WHERE_TO_CHANGE_TICKS: &str =
    "Enter opens the list of a tool, where you change what is selected.";
pub const LAST_TIME: &str = "last time";
pub const DISK: &str = "Disk";
pub const TOTAL: &str = "Total";
pub const WHICH_DISK: &str = ", disk of your home folder";
pub const NOT_KNOWN: &str = "not known";
pub const ENTER_READS_ALL: &str = "Enter shows the whole message";
pub const READING: &str = "Reading the history";
pub const WITHOUT_A_PROJECT: &str = "Containers without a Compose project";
pub const GROUPED_BY_PROJECT: &str =
    "Containers are grouped by Compose project. g groups them by kind again.";
pub const GROUPED_BY_KIND: &str = "Grouped by kind.";
pub const GROUPED_BY_PROJECT_ALREADY: &str = "Folders are grouped by project already.";
pub const GROUPED_BY_APPLICATION_ALREADY: &str = "Caches are grouped by application already.";
pub const GROUPED_BY_FOLDER_ALREADY: &str = "Installers are grouped by folder already.";
pub const APPLICATIONS_ARE_ONE_LIST: &str =
    "Applications are one list, and what each one leaves behind stands below it.";
pub const NO_SELECT_ALL_FOR_APPLICATIONS: &str = "Nothing was selected: here you choose each application yourself. Space selects the one at the cursor.";
pub const NO_KEEP_LIST_FOR_APPLICATIONS: &str = "The keep list holds folders and files only. Leave the application unselected: nothing goes that you did not select.";
pub const GO_FOR_GOOD: &str = "Uninstall for good";
pub const GO_TO_THE_TRASH: &str = "Move to the Trash";
pub const SOURCES: &str = "Sources:";
pub const NOTHING_MATCHES: &str = "Nothing matches the filter. Esc clears it.";
pub const THIS_GOES_TO_THE_TRASH: &str = "Goes to the Trash";
pub const CHECKING: &str = "Checking what comes next";
pub const GOES_ALONG: &str = "Goes with the folder around it, counted once";
pub const STAYS: &str = "stays";
pub const STAYS_UNDONE: &str = "left alone";
pub const FINE: &str = "fine";
pub const LOOK_AT_THIS: &str = "look at this";
pub const ADMINISTRATOR: &str = "administrator";
pub const USEFUL_NOW: &str = "useful now";
pub const IF_YOU_NEED_IT: &str = "if you need it";
pub const NEED_NOT_KNOWN: &str = "not known";
pub const A_REPORT_HAS_NO_BOX: &str = "Deepwash changes nothing here: only you can decide. The details name a command that shows more.";
pub const NOT_AVAILABLE: &str = "not available";
pub const NEVER_REMOVED: &str = "Never removed by Deepwash";
pub const MAY_BE_UNIQUE: &str = "may be unique";
pub const NO_MESSAGES: &str = "The scan left no message.";
pub const LAST_USE: &str = "Last use";
pub const LAST_CHANGE: &str = "Last change";
pub const KEPT: &str = "stays: you keep it";
pub const REMOVAL_ENDED: &str = "ended";
pub const MORE_WITH: &str = "more with";
pub const COSTLY: &str = "slow to rebuild";
pub const DOWNLOADED_AGAIN: &str = "to download again";
pub const LOSES_FILES: &str = "loses its files";
pub const LOSES_SETTINGS: &str = "loses settings";
pub const LONGEST_WAITS: &str =
    "An engine can take up to 5 minutes for one object, and up to 30 minutes for its build cache.";
pub const ENDED_FROM_OUTSIDE: &str =
    "Deepwash was asked to end. 'deepwash history' shows whether something was not finished.";
pub const HOW_TO_EMPTY_AN_ENGINE: &str =
    "To empty a whole engine, running containers included, quit and run 'deepwash docker --all'.";

pub fn say_too_small(width: u16, height: u16, least: (u16, u16)) -> Vec<String> {
    vec![
        "The terminal is too small.".into(),
        format!(
            "It has {width}x{height}, and {}x{} are needed.",
            least.0, least.1
        ),
        "Enlarge it, or quit with q and add --no-tui.".into(),
    ]
}

pub fn say_too_small_while_removing(way_out: WayOut, done: usize, count: usize) -> Vec<String> {
    let now = say_what_happens_now(way_out).trim_end_matches(':');
    vec![
        format!("{now}: {done} of {count} done."),
        "Enlarge the terminal to see more.".into(),
        "Esc stops after the current item.".into(),
    ]
}

pub fn say_ticked_many(many: TickedMany, way_out: WayOut) -> String {
    let noun = way_out.choose("more item", "more task");
    let mut text = if many.ticked == 0 {
        "Nothing more was selected.".into()
    } else {
        format!("Selected {}.", say_count(many.ticked, noun))
    };
    if many.despite_a_reason > 0 {
        text.push_str(&format!(
            " {} of them {} not selected by default, and the review says why.",
            many.despite_a_reason,
            say_was_or_were(many.despite_a_reason)
        ));
    }
    if many.left_as_data > 0 {
        text.push_str(&format!(
            " {} may hold data that exists nowhere else: select those one by one.",
            many.left_as_data
        ));
    }
    if many.left_otherwise > 0 {
        text.push_str(&format!(" {} cannot be selected.", many.left_otherwise));
    }
    text
}

pub fn say_despite(reason: &str, left_out: usize) -> String {
    match left_out {
        0 => format!("although {reason}"),
        _ => format!("although {reason} ({left_out} more)"),
    }
}

pub fn say_left_by_the_scan(count: usize, way_out: WayOut) -> String {
    let items = way_out.choose("items", "tasks");
    let was_or_were = say_was_or_were(count);
    format!("{count} of these {items} {was_or_were} not selected by default.")
}

fn say_was_or_were(count: usize) -> &'static str {
    if count == 1 { "was" } else { "were" }
}

pub fn say_unticked_many(count: usize, way_out: WayOut) -> String {
    format!("Unselected {}.", way_out.count(count))
}

pub fn say_unticked_along(count: usize) -> String {
    let items = say_count(count, "other item");
    format!("Unselected {items} too, which cannot go without this one.")
}

pub fn say_ticked_along(count: usize) -> String {
    let items = say_count(count, "other item");
    format!("Selected {items} too, which goes with this one.")
}

pub fn add_what_is_unticked_along(text: String, others: usize) -> String {
    if others == 0 {
        return text;
    }
    format!("{} {text}", say_unticked_along(others))
}

pub fn say_keeping(path: &str) -> String {
    format!("Unselected. Adding '{path}' to the keep list.")
}

pub fn say_kept(path: &str, file: &str) -> String {
    format!("'{path}' is in the keep list now, so no run removes it. That list is in {file}")
}

pub fn say_not_kept(path: &str, problem: &str) -> String {
    format!("'{path}' is not in the keep list, so later runs may offer it again: {problem}")
}

pub fn say_what_the_scan_does(detail: &str) -> String {
    format!("Now it {detail}")
}

pub fn say_not_written_as_kept(path: &str, problem: &str) -> String {
    format!(
        "'{path}' stays until you quit, but it is not in the keep list, so later runs may offer it again: {problem}"
    )
}

pub fn say_changed_ticks(changed: &ChangedTicks) -> String {
    let mut sentences = Vec::new();
    if !changed.ticked_again.is_empty() {
        sentences.push(format!(
            "Back in the list and selected again, as you had left it: {}.",
            list_some(&changed.ticked_again)
        ));
    }
    if !changed.dropped.is_empty() {
        sentences.push(format!(
            "Your selection was dropped where something changed since the last scan, so the scan chose again: {}.",
            list_some(&changed.dropped)
        ));
    }
    if !changed.no_longer_listed.is_empty() {
        sentences.push(format!(
            "Selected before and no longer in the list: {}.",
            list_some(&changed.no_longer_listed)
        ));
    }
    sentences.join(" ")
}

fn list_some(labels: &[String]) -> String {
    const SHOWN_AT_MOST: usize = 3;
    let shown = labels.iter().take(SHOWN_AT_MOST);
    let shown: Vec<&str> = shown.map(String::as_str).collect();
    let hidden = labels.len() - shown.len();
    let shown = shown.join(", ");
    if hidden > 0 {
        format!("{shown} and {hidden} more")
    } else {
        shown
    }
}

pub fn name_order(order: Sort) -> &'static str {
    match order {
        Sort::Grouped => "Sorted by group.",
        Sort::Biggest => "Sorted by size, biggest first.",
        Sort::Oldest => "Sorted by age, oldest first.",
        Sort::Name => "Sorted by name.",
    }
}
