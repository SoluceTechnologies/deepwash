use super::live_terminal::LiveTerminal;
use crate::support::{MadeUpHome, create_file, is_there};

#[test]
fn a_cache_goes_from_the_interface_and_its_neighbours_stay() {
    let home = MadeUpHome::new();
    let (cache, costly) = (home.create_cache(), home.create_costly_cache());
    let beside = cache.with_file_name("other-tool");
    create_file(&beside.join("entry"), 30, 10);
    let Some(mut terminal) = LiveTerminal::open(&home, "\"$DEEPWASH\" clean") else {
        return;
    };
    let screen = terminal.wait_for("1 item selected");
    assert!(screen.contains("› 2 Clean"), "{screen}");
    terminal.type_text("n");
    terminal.wait_for("0 items selected");
    terminal.type_text("/pnpm\r ");
    terminal.read_then_type("1 item selected", "\r");
    let review = terminal.wait_for("Will be removed permanently");
    assert!(review.contains("pnpm cache") && review.contains("[x]"));
    assert!(!review.contains("Playwright"), "{review}");
    terminal.read_then_type("Will be removed permanently", "\r");
    assert!(is_there(&cache));
    terminal.read_then_type("Press Enter or y to remove", "\r");
    terminal.wait_for("Removed 1 item");
    assert!(!is_there(&cache) && is_there(&costly) && is_there(&beside));
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 0);
    let (_, history) = home.run_json(&["history"]);
    let runs = history["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 1, "{history}");
    assert_eq!(runs[0]["items"].as_array().unwrap().len(), 1);
    assert_eq!(runs[0]["items"][0]["rule"], "pnpm-cache");
}
