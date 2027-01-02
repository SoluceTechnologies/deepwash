use super::live_terminal::LiveTerminal;
use crate::support::{MadeUpHome, create_file, is_there};

const HAS_A_TRASH: bool = cfg!(target_os = "linux");
const ANALYZE: &str = "\"$DEEPWASH\" analyze videos";

fn open(command: &str) -> Option<(MadeUpHome, LiveTerminal)> {
    open_after(command, |_| {})
}

fn open_after(
    command: &str,
    prepare: impl FnOnce(&MadeUpHome),
) -> Option<(MadeUpHome, LiveTerminal)> {
    let home = MadeUpHome::new();
    let videos = home.locate(&["videos"]);
    create_file(
        &videos.join("2019").join("may").join("film.mkv"),
        500,
        900_000,
    );
    create_file(&videos.join("2020").join("trip.mkv"), 30, 300_000);
    create_file(&videos.join("notes.txt"), 3, 10);
    prepare(&home);
    let command = format!("cd \"$HOME\" && {command}");
    let terminal = LiveTerminal::open(&home, &command)?;
    Some((home, terminal))
}

#[test]
fn the_explorer_opens_folders_goes_back_and_changes_nothing() {
    let Some((home, mut terminal)) = open(ANALYZE) else {
        return;
    };
    terminal.wait_for("3 files");
    let screen = terminal.wait_for("2019/");
    assert!(screen.contains("› 7 Analyze"), "{screen}");
    terminal.type_text("\r");
    terminal.wait_for("~/videos/2019");
    terminal.wait_for("may/");
    terminal.type_text(" ");
    terminal.wait_for(if HAS_A_TRASH {
        "1 item selected, "
    } else {
        "Nothing can be selected here"
    });
    terminal.type_text("\u{1b}[D");
    terminal.wait_for("2020/");
    terminal.type_text("t");
    terminal.wait_for("largest files");
    terminal.type_text("\r");
    terminal.wait_for("~/videos/2019/may");
    terminal.wait_for("500 days ago");
    let folder = home.locate(&["videos", "2019", "may"]);
    create_file(&folder.join("another.mkv"), 1, 400_000);
    terminal.type_text("rr");
    terminal.wait_for("another.mkv");
    terminal.type_text("q");
    let ended = terminal.end();
    assert_eq!(ended.code, 0, "{}", ended.text);
    ended.read_what_follows_the_screen();
    let dirs = home.locate_dirs();
    assert!(!is_there(&dirs.state) && !is_there(&dirs.cache));
    let film = home.locate(&["videos", "2019", "may", "film.mkv"]);
    assert!(is_there(&film));
}

#[test]
fn a_copied_path_reaches_the_terminal_in_its_own_sequence() {
    let Some((_home, mut terminal)) = open(ANALYZE) else {
        return;
    };
    terminal.wait_for("2019/");
    terminal.wait_for("3 files");
    terminal.type_text("c");
    terminal.wait_for("Given to the clipboard: ");
    terminal.type_text("q");
    let ended = terminal.end();
    assert_eq!(ended.code, 0);
    assert!(ended.text.contains("\u{1b}]52;c;"), "{}", ended.text);
}

#[test]
fn a_file_closes_with_2_and_a_depth_prints_text() {
    let Some((_home, mut terminal)) = open("\"$DEEPWASH\" analyze videos/notes.txt") else {
        return;
    };
    terminal.wait_for("is not a folder that can be read");
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 2);
    let Some((_home, terminal)) = open(&format!("{ANALYZE} --depth 2")) else {
        return;
    };
    let ended = terminal.end();
    assert!(!ended.used_the_screen(), "{}", ended.text);
    assert!(ended.text.contains("may"), "{}", ended.text);
}

#[cfg(target_os = "linux")]
#[test]
fn what_is_marked_goes_to_the_trash_only_after_the_review_and_the_letter_y() {
    let Some((home, mut terminal)) = open(ANALYZE) else {
        return;
    };
    let locate = |names: &[&str]| home.locate(names);
    let film = locate(&["videos", "2019", "may", "film.mkv"]);
    terminal.wait_for("3 files");
    terminal.wait_for("2019/");
    terminal.type_text(" ");
    terminal.read_then_type("1 item selected, ", "d");
    terminal.read_then_type("Will be moved to the Trash", "\r");
    terminal.read_then_type("Press y to move to the Trash", "\r");
    terminal.read_then_type("Enter does not count here", "y");
    let screen = terminal.wait_for("Moved to the Trash at ~/.own/data/Trash: 1 item");
    assert!(screen.contains("› result"), "{screen}");
    assert!(!is_there(&film));
    let trash = [".own", "data", "Trash"];
    let waiting = [&trash[..], &["files", "2019", "may", "film.mkv"]].concat();
    assert!(is_there(&locate(&waiting)));
    terminal.read_then_type("Enter back to the folders, read again", "\r");
    terminal.wait_for("2 files");
    terminal.type_text("q");
    let ended = terminal.end();
    assert_eq!(ended.code, 0, "{}", ended.text);
    let after = ended.read_what_follows_the_screen();
    assert!(after.contains("Moved to the Trash at"), "{after}");
    assert!(is_there(&locate(&["videos", "2020", "trip.mkv"])));
    let history = home.run_json(&["history"]).1;
    let item = &history["runs"][0]["items"][0];
    assert_eq!(item["outcome"], "trashed", "{item:#}");
}

#[cfg(target_os = "linux")]
fn assert_refused_at_the_mark(mut terminal: LiveTerminal, reason: &str) {
    terminal.wait_for("2019/");
    terminal.wait_for("3 files");
    terminal.type_text(" ");
    terminal.wait_for("'2019' cannot be selected");
    let screen = terminal.wait_for(reason);
    assert!(!screen.contains("selected, "), "{screen}");
    terminal.type_text("d");
    let screen = terminal.wait_for("Nothing is selected");
    assert!(
        screen.contains("[-]") && !screen.contains("[x]"),
        "{screen}"
    );
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 0);
}

#[cfg(target_os = "linux")]
#[test]
fn a_kept_folder_is_refused_as_soon_as_it_is_marked() {
    let Some((home, terminal)) = open_after(ANALYZE, |home| {
        let kept = home.locate(&["videos", "2019"]);
        home.write_config(&format!("keep = ['{}']\n", kept.display()));
    }) else {
        return;
    };
    assert_refused_at_the_mark(terminal, "keep list");
    assert!(is_there(&home.locate(&["videos", "2019", "may"])));
}

#[cfg(target_os = "linux")]
#[test]
fn the_folder_in_which_the_shell_stands_is_refused_as_soon_as_it_is_marked() {
    let standing = "cd videos/2019 && \"$DEEPWASH\" analyze ..";
    let Some((home, terminal)) = open(standing) else {
        return;
    };
    assert_refused_at_the_mark(terminal, "works in it");
    assert!(is_there(&home.locate(&["videos", "2019", "may"])));
}

#[cfg(target_os = "linux")]
#[test]
fn what_changes_during_the_last_question_stays_and_the_result_says_so() {
    let Some((home, mut terminal)) = open(ANALYZE) else {
        return;
    };
    terminal.wait_for("3 files");
    terminal.wait_for("2019/");
    terminal.type_text(" ");
    terminal.read_then_type("1 item selected, ", "d");
    terminal.read_then_type("Will be moved to the Trash", "\r");
    terminal.wait_for("Press y to move to the Trash");
    let late = home.locate(&["videos", "2019", "may", "only-copy.txt"]);
    create_file(&late, 2_000, 10);
    terminal.read_then_type("Press y to move to the Trash", "y");
    terminal.wait_for("it changed since you saw it");
    assert!(is_there(&late));
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 3);
    assert!(!is_there(&home.locate(&[".own", "data", "Trash"])));
}
