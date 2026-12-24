use super::list::{Lost, Sort, TickedMany};
use super::theme::Symbols;
use crate::out::words::say_count;

pub const NAME: &str = "deepwash";
pub const WORKING: &str = "...";
pub const WAIT_FOR_THE_SCAN: &str =
    "The scan is not complete yet. Items can be ticked when their sizes are known.";
pub const LOOKING: &str = "looking,";
pub const NOTHING_IS_TICKED: &str =
    "Nothing is ticked, so there is nothing to review. Space ticks the item at the cursor.";
pub const NO_KEEP_LIST_FOR_OBJECTS: &str = "The keep list holds folders only, not containers, images or volumes. Leave the item unticked, or start with 'deepwash docker --exclude IDENTIFIER'.";
pub const TOO_FAST: &str =
    "That key came too soon to count, or was held down. Read this page, then press it again.";
pub const ENTER_DOES_NOT_COUNT: &str = "Enter does not count here, because something ticked may exist nowhere else. Press y to remove, Esc to go back.";
pub const ABOUT_DOCKER: &str = "containers, images and caches";
pub const ABOUT_PURGE: &str = "build output of your projects";
pub const SCANNING: &str = "Looking for what can be removed";
pub const COMES_LATER: &str = "This page comes with a later beta.";
pub const USE_THE_OVERVIEW_LATER: &str =
    "Until then, open Docker with 2 or Purge with 3 to see what can be removed.";
pub const USE_THE_HISTORY_COMMAND: &str =
    "Until then, 'deepwash history' shows what the previous runs removed.";
pub const NOTHING_MATCHES: &str = "Nothing matches the filter. Esc clears it.";
pub const GOES: &str = "Goes for good";
pub const REMOVING: &str = "Now:";
pub const CHECKING: &str = "Checking what comes next";
pub const GOES_ALONG: &str = "Goes with the folder around it, counted once";
pub const STAYS: &str = "stays";
pub const NOT_AVAILABLE: &str = "not available";
pub const MAY_BE_UNIQUE: &str = "data";
pub const NO_MESSAGES: &str = "The scan left no message.";
const NOT_EXACT: &str = "~";
pub const LAST_USE: &str = "Last use";
pub const MORE_WITH: &str = "more with";
pub const COSTLY: &str = "costly";
pub const NOTHING_WAS_REMOVED: &str = "Nothing was removed.";
pub const PRESS_ENTER_OR_Y: &str = "Press Enter or y to remove, Esc to go back.";
pub const PRESS_ONLY_Y: &str = "Press y to remove, Esc to go back. Enter does not count here, because something ticked may exist nowhere else.";
pub const STOPPING: &str = "Stopping: what is being removed is finished first, the rest stays. Ctrl-C leaves at once, and may leave an item half removed.";
pub const LONGEST_WAITS: &str =
    "An engine can take up to 5 minutes for one object, and up to 30 minutes for its build cache.";
pub const ENDED_FROM_OUTSIDE: &str =
    "Deepwash was asked to end. 'deepwash history' shows whether something was being removed.";
pub const LEFT_AT_ONCE: &str = "Stopped at once. 'deepwash history' shows what was being removed.";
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

pub fn say_too_small_while_removing(done: usize, count: usize) -> Vec<String> {
    vec![
        format!("Removing: {done} of {count} done."),
        "Enlarge the terminal to see more.".into(),
        "Esc stops after the current item.".into(),
    ]
}

pub fn say_ticked_many(many: TickedMany) -> String {
    let mut text = if many.ticked == 0 {
        "Nothing more was ticked.".into()
    } else {
        format!("Ticked {}.", say_count(many.ticked, "more item"))
    };
    if many.left_as_data > 0 {
        text.push_str(&format!(
            " {} may hold data that exists nowhere else: tick those one by one.",
            many.left_as_data
        ));
    }
    if many.left_otherwise > 0 {
        text.push_str(&format!(" {} cannot be ticked.", many.left_otherwise));
    }
    text
}

pub fn say_unticked_many(count: usize) -> String {
    format!("Unticked {}.", say_count(count, "item"))
}

pub fn say_unticked_along(count: usize) -> String {
    let items = say_count(count, "other item");
    format!("Unticked {items} too, which cannot go without this one.")
}

pub fn add_what_is_unticked_along(text: String, others: usize) -> String {
    if others == 0 {
        return text;
    }
    format!("{} {text}", say_unticked_along(others))
}

pub fn say_keeping(path: &str) -> String {
    format!("Unticked. Adding '{path}' to the keep list.")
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

pub fn say_nothing_can_be_removed(problem: &str) -> String {
    format!("nothing can be removed for now: {problem}")
}

pub fn say_not_written_as_kept(path: &str, problem: &str) -> String {
    format!(
        "'{path}' stays until you quit, but it is not in the keep list, so later runs may offer it again: {problem}"
    )
}

pub fn say_lost_ticks(lost: &Lost) -> String {
    let mut sentences = Vec::new();
    if !lost.dropped.is_empty() {
        sentences.push(format!(
            "Your tick was dropped where something changed since the last scan, so the scan chose again: {}.",
            list_some(&lost.dropped)
        ));
    }
    if !lost.no_longer_listed.is_empty() {
        sentences.push(format!(
            "Ticked before and no longer in the list: {}.",
            list_some(&lost.no_longer_listed)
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
        Sort::Oldest => "Sorted by last use, oldest first.",
        Sort::Name => "Sorted by name.",
    }
}

type HelpSection = (&'static str, Vec<(String, String)>);

pub fn list_help(symbols: &Symbols) -> Vec<HelpSection> {
    let write = |entries: &[(&str, &str)]| {
        let entries = entries.iter();
        entries
            .map(|(key, meaning)| (key.to_string(), meaning.to_string()))
            .collect()
    };
    let (arrows, right) = (symbols.up_and_down, symbols.right);
    vec![
        (
            "In a list",
            write(&[
                (
                    arrows,
                    "move, also with j and k, Page Up, Page Down, Home, End and the mouse",
                ),
                ("Space", "tick or untick the item. A click does the same"),
                (
                    "a",
                    "tick everything shown, except what may hold data that exists nowhere else",
                ),
                ("n", "untick everything shown"),
                (right, "all details of the item, also with l"),
                (
                    "/",
                    "show only the names that hold a text. Hidden items keep their ticks",
                ),
                ("s", "sort by group, size, last use or name"),
                (
                    "K",
                    "keep: add the folder to the keep list, so that no run removes it",
                ),
                ("r", "scan again. Your ticks stay on what did not change"),
                ("m", "read the messages of the scan"),
                (
                    "Tab",
                    "go to the list of tools and back. 1 to 4 open a tool",
                ),
            ]),
        ),
        (
            "To remove",
            write(&[
                (
                    "Enter",
                    "from the list: review what is ticked. From the review: go on to the last question. Nothing goes before that question is answered",
                ),
                (
                    "y",
                    "answers the last question. It is the only key that does when something ticked may exist nowhere else",
                ),
                (
                    "Esc",
                    "one page back. During a removal: stop after the items being removed",
                ),
                (
                    "Ctrl-C",
                    "during a removal: the same, and a second one leaves at once. Elsewhere: quit",
                ),
                ("q", "quit. During a removal: the same as Esc"),
            ]),
        ),
        (
            "Marks",
            write(&[
                ("[x]", "ticked, goes when you confirm"),
                ("[ ]", "not ticked, stays"),
                ("[-]", "not available, with the reason in its details"),
                (NOT_EXACT, "in front of a size: estimated"),
                (symbols.at_least, "in front of a size: at least this much"),
                (
                    COSTLY,
                    "can be made again, but with a large download or maybe not the same",
                ),
                (MAY_BE_UNIQUE, "may exist nowhere else"),
            ]),
        ),
        (
            "Good to know",
            write(&[
                ("--no-tui", "prints the same list as text"),
                ("docker --all", HOW_TO_EMPTY_AN_ENGINE),
                (
                    "mouse",
                    "to select text, hold Shift while dragging. Some terminals use Option or Fn",
                ),
            ]),
        ),
    ]
}
