use std::fs;

use super::fixtures::{TOOL, Workshop, explain_skip};
use super::removal::Removal;
use crate::model::Selection;
use crate::platform::MadeUpProgram;
use crate::rules::RuleBook;
use crate::safety::System;

const WITH_PATCHES: &str = "paths.linux = ['~/.cache/tool']\nunless_it_holds = ['patch', 'MCP-']";

#[test]
fn a_cache_that_holds_what_may_be_the_only_copy_is_not_available() {
    for name in ["patch1700000000-12", "PATCH", "mcp-chrome-profile/Cookies"] {
        let workshop = Workshop::new(&[("tool", WITH_PATCHES)]);
        workshop.write(".cache/tool/repo/entry");
        workshop.write(&format!(".cache/tool/{name}"));
        let reason = explain_skip(&workshop.find_only()).to_string();
        let entry = name.split('/').next().unwrap();
        assert!(reason.contains(&format!("it holds '{entry}'")), "{reason}");
    }
}

#[test]
fn another_name_and_a_deeper_one_do_not_hold_a_cache_back() {
    let workshop = Workshop::new(&[("tool", WITH_PATCHES)]);
    workshop.write(".cache/tool/repo/patch");
    workshop.write(".cache/tool/my-patch");
    assert!(workshop.find_only().preselected);
}

#[test]
fn each_match_is_looked_into_for_itself() {
    let rule = "paths.linux = ['~/.tool/*']\nunless_it_holds = ['patch']";
    let workshop = Workshop::new(&[("tool", rule)]);
    workshop.write(".tool/one/patch1");
    workshop.write(".tool/two/entry");
    let plan = workshop.scan();
    assert!(explain_skip(&workshop.find(&plan, ".tool/one")).contains("patch1"));
    assert!(workshop.find(&plan, ".tool/two").preselected);
}

#[test]
fn a_rule_without_this_condition_does_not_open_the_folder_of_another_one() {
    let workshop = Workshop::new(&[
        ("careful", WITH_PATCHES),
        ("free", "paths.linux = ['~/.cache/other']"),
    ]);
    workshop.write(".cache/tool/patch1");
    workshop.write(".cache/other/patch1");
    let plan = workshop.scan();
    assert!(workshop.find(&plan, ".cache/other").preselected);
    explain_skip(&workshop.find(&plan, ".cache/tool"));
}

#[test]
fn a_patch_that_appears_after_the_scan_stays_with_its_cache() {
    for cache in [".cache/pre-commit", ".cache/ms-playwright"] {
        let name = if cache.ends_with("commit") {
            "patch17-1"
        } else {
            "mcp-chrome-profile"
        };
        let mut removal = Removal::prepare(RuleBook::load().unwrap(), System::Linux);
        let hook = removal.workshop.write(&format!("{cache}/repo/hook"));
        let home = removal.workshop.home.clone();
        let appeared = home.join(cache).join(name);
        let applied = removal.remove(|plan| {
            let ids: Vec<String> = plan.items.iter().map(|item| item.id.clone()).collect();
            assert_eq!(ids.len(), 1, "{ids:?}");
            fs::write(&appeared, "the only copy").unwrap();
            let mut selection = Selection::default();
            assert!(selection.tick_what_may_go(plan, &ids).is_empty());
            selection
        });
        assert_eq!(applied.report.skipped, 1);
        assert_eq!(fs::read(&appeared).unwrap(), b"the only copy");
        assert!(hook.exists());
    }
}

#[test]
fn a_running_program_is_named_before_what_the_folder_holds() {
    let rule = format!("{TOOL}\nunless_it_holds = ['patch']\nskip_if_running = ['tool']");
    let mut workshop = Workshop::new(&[("tool", &rule)]);
    workshop.write(".cache/tool/patch1");
    workshop.programs = vec![MadeUpProgram::named("tool")];
    assert!(explain_skip(&workshop.find_only()).starts_with("tool is running"));
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_listed_is_not_available() {
    use std::os::unix::fs::PermissionsExt;

    use crate::platform::is_root_user;
    use crate::safety::tests::fixtures::report_not_run;

    if is_root_user() {
        return report_not_run("the administrator can read every folder");
    }
    let workshop = Workshop::new(&[("tool", WITH_PATCHES)]);
    workshop.write(".cache/tool/entry");
    let folder = workshop.path(".cache/tool");
    let allow = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
    allow(0o300);
    let plan = workshop.scan();
    allow(0o700);
    let item = workshop.find(&plan, ".cache/tool");
    assert!(explain_skip(&item).contains("could not be read"));
}
