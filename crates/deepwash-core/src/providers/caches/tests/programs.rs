use super::fixtures::{TOOL, Workshop, explain_skip, list_reasons};
use crate::model::State;
use crate::platform::MadeUpProgram;

const CHROME: &str = "paths.linux = ['~/.cache/chrome', '~/.chrome/*/Cache']
skip_if_running = ['chrome', 'Google Chrome']";

#[test]
fn a_running_owner_skips_its_cache() {
    let mut workshop = Workshop::new(&[("chrome", CHROME), ("tool", TOOL)]);
    workshop.write(".cache/chrome/entry");
    workshop.write(".chrome/Default/Cache/entry");
    workshop.write(".cache/tool/entry");
    assert!(workshop.scan().items.iter().all(|item| item.preselected));
    workshop.programs = vec![MadeUpProgram::named("Google Chrome")];
    let plan = workshop.scan();
    for place in [".cache/chrome", ".chrome/Default/Cache"] {
        let item = workshop.find(&plan, place);
        let expected = "Google Chrome is running. Close it, then scan again";
        assert_eq!(explain_skip(&item), expected);
        assert!(!item.preselected);
    }
    assert!(workshop.find(&plan, ".cache/tool").preselected);
}

#[test]
fn the_terminal_that_runs_deepwash_skips_its_own_cache() {
    let rule = format!("{TOOL}\nskip_if_running = ['ghostty']");
    let mut workshop = Workshop::new(&[("ghostty", &rule)]);
    workshop.write(".cache/tool/entry");
    workshop.waiting_programs = vec![MadeUpProgram::named("ghostty")];
    let reason = explain_skip(&workshop.find_only()).to_string();
    assert!(reason.starts_with("ghostty is running"), "{reason}");
}

#[test]
fn a_cache_in_which_a_program_runs_is_skipped() {
    let mut workshop = Workshop::new(&[("browsers", "paths.linux = ['~/.cache/browsers/*']")]);
    workshop.write(".cache/browsers/one/chrome");
    workshop.write(".cache/browsers/two/chrome");
    let item = workshop.find(&workshop.scan(), ".cache/browsers/one");
    let mut program = MadeUpProgram::named("chrome");
    program.file = Some(workshop.path(".cache/browsers/one/chrome"));
    workshop.programs = vec![program];
    let plan = workshop.scan();
    let used = workshop.find(&plan, ".cache/browsers/one");
    let expected = "chrome runs in this folder. Close it, then scan again";
    assert_eq!(explain_skip(&used), expected);
    let idle = workshop.find(&plan, ".cache/browsers/two");
    assert_eq!(idle.state, State::Available);
    assert!(idle.preselected);
    workshop.refuse(&item, expected);
}

#[test]
fn an_unreadable_program_list_ticks_nothing_and_skips_rules_that_ask() {
    let mut workshop = Workshop::new(&[("chrome", CHROME), ("tool", TOOL)]);
    workshop.write(".cache/chrome/entry");
    workshop.write(".cache/tool/entry");
    workshop.are_programs_unknown = true;
    let plan = workshop.scan();
    let skipped = workshop.find(&plan, ".cache/chrome");
    let reason = explain_skip(&skipped);
    assert!(reason.contains("could not be listed"), "{reason}");
    let listed = workshop.find(&plan, ".cache/tool");
    assert_eq!(listed.state, State::Available);
    assert!(!listed.preselected);
    assert!(list_reasons(&listed)[0].contains("could not be listed"));
    assert_eq!(plan.notes.len(), 1, "{:?}", plan.notes);
    assert!(
        plan.notes[0].contains("running programs"),
        "{:?}",
        plan.notes
    );
    workshop.refuse(&listed, "could not be listed");
}

#[test]
fn the_programs_are_not_read_when_no_cache_is_found() {
    let mut workshop = Workshop::new(&[("chrome", CHROME)]);
    workshop.are_programs_unknown = true;
    assert!(workshop.scan().notes.is_empty());
}
