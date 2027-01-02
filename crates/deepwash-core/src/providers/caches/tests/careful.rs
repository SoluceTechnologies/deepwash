use super::fixtures::{TOOL, Workshop, explain_skip, list_reasons, set_age};
use crate::model::Risk;
use crate::platform::MadeUpProgram;
use crate::safety::tests::fixtures::link_to_folder;

#[test]
fn a_folder_reached_by_two_rules_follows_the_more_careful_one() {
    let costly = "paths.linux = ['~/.linked/tool']\nrisk = 'costly'\ncaution = 'Slow'
skip_if_running = ['slow']";
    let asked = "paths.linux = ['~/.again/tool']\nskip_if_running = ['asked']";
    let rules = [("tool", TOOL), ("costly", costly), ("asked", asked)];
    for rules in [rules, [rules[2], rules[1], rules[0]]] {
        let mut workshop = Workshop::new(&rules);
        workshop.write(".cache/tool/entry");
        for link in [".linked", ".again"] {
            link_to_folder(&workshop.path(".cache"), &workshop.path(link));
        }
        let item = workshop.find_only();
        assert_eq!(item.risk, Risk::Costly);
        assert!(!item.preselected);
        workshop.programs = vec![MadeUpProgram::named("asked")];
        let item = workshop.find_only();
        assert!(explain_skip(&item).starts_with("asked is running"));
    }
}

#[test]
fn the_conditions_of_every_rule_that_reaches_a_folder_count() {
    let careful = "paths.linux = ['~/.linked/tool']\nmin_age_days = 60
skip_if_running = ['slow']";
    for rules in [
        [("free", TOOL), ("careful", careful)],
        [("careful", careful), ("free", TOOL)],
    ] {
        let mut workshop = Workshop::new(&rules);
        let file = workshop.write(".cache/tool/entry");
        link_to_folder(&workshop.path(".cache"), &workshop.path(".linked"));
        let item = workshop.find_only();
        assert!(!item.preselected);
        assert_eq!(list_reasons(&item), ["it changed in the last 60 days"]);
        set_age(&file, 90);
        let item = workshop.find_only();
        assert!(item.preselected);
        workshop.ask_guard(&item).unwrap();
        set_age(&file, 30);
        workshop.refuse(&item, "changed in the last 60 days");
        set_age(&file, 90);
        workshop.programs = vec![MadeUpProgram::named("slow")];
        assert!(explain_skip(&workshop.find_only()).starts_with("slow is running"));
        workshop.refuse(&item, "slow is running");
    }
}

#[test]
fn the_cautions_of_every_rule_are_told_once() {
    let write = |path: &str, risk: &str, caution: &str| {
        format!("paths.linux = ['{path}']\nrisk = '{risk}'\ncaution = '{caution}'")
    };
    let costly = write("~/.cache/tool", "costly", "Slow");
    let again = write("~/.again/tool", "costly", "Slow");
    let data = write("~/.linked/tool", "data", "Only copy");
    let workshop = Workshop::new(&[("costly", &costly), ("again", &again), ("data", &data)]);
    workshop.write(".cache/tool/entry");
    for link in [".linked", ".again"] {
        link_to_folder(&workshop.path(".cache"), &workshop.path(link));
    }
    let item = workshop.find_only();
    assert_eq!(item.risk, Risk::Data);
    assert_eq!(item.details[0].1, "data");
    assert_eq!(list_reasons(&item), ["Only copy", "Slow"]);
}
