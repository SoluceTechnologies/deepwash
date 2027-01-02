use super::live_terminal::LiveTerminal;
use crate::support::{MadeUpHome, create_file, is_there};

const ANALYZE: &str = "\"$DEEPWASH\" analyze videos";

fn open(command: &str) -> Option<(MadeUpHome, LiveTerminal)> {
    let home = MadeUpHome::new();
    let videos = home.locate(&["videos"]);
    create_file(
        &videos.join("2019").join("may").join("film.mkv"),
        500,
        900_000,
    );
    create_file(&videos.join("2020").join("trip.mkv"), 30, 300_000);
    create_file(&videos.join("notes.txt"), 3, 10);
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
    assert!(screen.contains("› 6 Analyze"), "{screen}");
    terminal.type_text("\r");
    terminal.wait_for("~/videos/2019");
    terminal.wait_for("may/");
    terminal.type_text(" ");
    terminal.wait_for("1 item selected, ");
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
