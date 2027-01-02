use super::{
    COSTLY, DOWNLOADED_AGAIN, HOW_TO_EMPTY_AN_ENGINE, LOSES_FILES, LOSES_SETTINGS, MAY_BE_UNIQUE,
};
use crate::tui::theme::Symbols;

const NOT_EXACT: &str = "~";

type HelpSection = (&'static str, Vec<(String, String)>);

pub fn list_help(symbols: &Symbols, is_in_a_list: bool) -> Vec<HelpSection> {
    let write = |entries: &[(&str, &str)]| {
        let entries = entries.iter();
        entries
            .map(|(key, meaning)| (key.to_string(), meaning.to_string()))
            .collect()
    };
    let (arrows, right) = (symbols.up_and_down, symbols.right);
    let mut sections = vec![
        (
            "On the overview and in the history",
            write(&[
                (arrows, "choose a tool or a run, also with the mouse"),
                ("Enter", "open it"),
                ("Esc", "go back to the list of the runs, or to the overview"),
                ("r", "scan every tool again, or read the journal again"),
            ]),
        ),
        (
            "In a list",
            write(&[
                (
                    arrows,
                    "move, also with j and k, Page Up, Page Down, Home, End and the mouse",
                ),
                (
                    "Space",
                    "select or unselect the item. A click does the same",
                ),
                (
                    "a",
                    "select everything shown, except what may hold data that exists nowhere else",
                ),
                ("n", "unselect everything shown"),
                (right, "all details of the item, also with l"),
                (
                    "/",
                    "show only the names that hold a text. Hidden items stay as they were, selected or not",
                ),
                ("s", "sort by group, size, age or name"),
                ("g", "group containers by Compose project, or by kind again"),
                (
                    "K",
                    "keep: add the folder to the keep list, so that no run removes it",
                ),
                (
                    "r",
                    "scan again. Your selection stays on what did not change",
                ),
                ("m", "read the messages of the scan"),
                (
                    "Tab",
                    "go to the list of tools and back. 1 to 6 open a page",
                ),
            ]),
        ),
        (
            "To remove",
            write(&[
                (
                    "Enter",
                    "from the list: review what is selected. From the review: go on to the last question. Nothing is removed before that question is answered",
                ),
                (
                    "y",
                    "answers the last question. It is the only key that does when a selected item may exist nowhere else",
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
                ("[x]", "selected, removed when you confirm"),
                ("[ ]", "not selected, stays"),
                ("[-]", "not available, with the reason in its details"),
                (NOT_EXACT, "in front of a size: estimated"),
                (symbols.at_least, "in front of a size: at least this much"),
                (
                    COSTLY,
                    "can be made again, but with a large download or maybe not the same",
                ),
                (
                    LOSES_FILES,
                    "a container: what was written inside it is lost",
                ),
                (
                    LOSES_SETTINGS,
                    "a network: its settings may be saved nowhere else",
                ),
                (
                    DOWNLOADED_AGAIN,
                    "an installer: when you need it again, it has to be downloaded",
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
    ];
    if is_in_a_list {
        sections.swap(0, 1);
    }
    sections
}
