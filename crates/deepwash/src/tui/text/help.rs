use super::{
    ADMINISTRATOR, COSTLY, DOWNLOADED_AGAIN, FINE, HOW_TO_EMPTY_AN_ENGINE, IF_YOU_NEED_IT,
    LOOK_AT_THIS, LOSES_FILES, LOSES_SETTINGS, MAY_BE_UNIQUE, NEED_NOT_KNOWN, USEFUL_NOW,
};
use crate::run::{LOSES_DATA, MAY_TAKE_MORE};
use crate::tui::message::Screen;
use crate::tui::theme::Symbols;

const NOT_EXACT: &str = "~";

type HelpSection = (&'static str, Vec<(String, String)>);

pub fn list_help(symbols: &Symbols, screen: Screen) -> Vec<HelpSection> {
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
                ("r", "scan every tool again, or read the history again"),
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
                    "select everything shown, except what may hold data that exists nowhere else. Not in Uninstall, where you choose each application yourself",
                ),
                ("n", "unselect everything shown"),
                (right, "all details of the item, also with l"),
                (
                    "/",
                    "show only the names that hold a text. Hidden items stay as they were, selected or not",
                ),
                (
                    "s",
                    "sort by group, size, age or name, and applications by size or name",
                ),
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
                    "go to the list of tools and back. 1 to 9 open a page, and 0 opens the last one",
                ),
            ]),
        ),
        (
            "On what this computer needs",
            write(&[
                (
                    "Space",
                    "select or unselect the task. A report has no box: only you can decide about it",
                ),
                (
                    "Enter",
                    "review the selected tasks. Nothing is done before the last question is answered",
                ),
                (right, "why it is useful, what it does, and the command"),
                (
                    "a",
                    "select every task, also those that are not known to be needed or that need the administrator",
                ),
                ("r", "check again"),
                (USEFUL_NOW, "a check found that the task is needed"),
                (
                    LOOK_AT_THIS,
                    "a check found something that only you can decide about",
                ),
                (
                    IF_YOU_NEED_IT,
                    "nothing tells whether it is needed. Its details say when it helps",
                ),
                (NEED_NOT_KNOWN, "the check could not tell"),
                (
                    ADMINISTRATOR,
                    "the task needs the rights of the administrator",
                ),
                (FINE, "nothing to do"),
            ]),
        ),
        (
            "In the explorer",
            write(&[
                (
                    "Enter",
                    "open the folder, also with l, the right arrow or a click. From the largest or the old files: open the folder that holds the file",
                ),
                (
                    "Esc",
                    "go back to the folder around, also with h or the left arrow",
                ),
                (
                    "Space",
                    "select or unselect it, also with a click on its box. Deepwash first checks whether it may go to the Trash",
                ),
                (
                    "d",
                    "review what is selected, and move it to the Trash once you confirm. Delete does the same",
                ),
                ("m", "more about it: why it is special, and its whole path"),
                ("n", "unselect everything, also in the other folders"),
                ("t", "the largest files of every folder, and back"),
                ("o", "the largest files not changed for a year, and back"),
                ("/", "show only the names that hold a text"),
                ("s", "sort by size, name or age"),
                ("v", "show it in the file manager"),
                ("c", "give its path to the clipboard"),
                ("r", "read every folder again"),
            ]),
        ),
        (
            "On the state of the computer",
            write(&[
                (
                    right,
                    "everything that was read, what costs points and what is not available, also with Enter",
                ),
                (arrows, "scroll, when the page is longer than the window"),
            ]),
        ),
        (
            "To remove, or to do a task",
            write(&[
                (
                    "Enter",
                    "from the list: review what is selected. From the review: go on to the last question. Nothing happens before that question is answered",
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
                (
                    "[x]",
                    "selected, removed, moved to the Trash or done when you confirm",
                ),
                ("[ ]", "not selected, stays"),
                ("[-]", "not available, with the reason in its details"),
                ("[+]", "inside a folder that is selected, and goes with it"),
                ("[?]", "being checked, not selected yet"),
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
                (
                    LOSES_DATA,
                    "an application: its own uninstaller deletes its data too",
                ),
                (
                    MAY_TAKE_MORE,
                    "an application: another one goes with it, or nobody knows what its uninstaller deletes",
                ),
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
    let shown_first = match screen {
        Screen::Overview | Screen::History => 0,
        Screen::Clean | Screen::Docker | Screen::Purge | Screen::Installer | Screen::Uninstall => 1,
        Screen::Optimize => 2,
        Screen::Analyze => 3,
        Screen::Status => 4,
    };
    sections[..=shown_first].rotate_right(1);
    sections
}
