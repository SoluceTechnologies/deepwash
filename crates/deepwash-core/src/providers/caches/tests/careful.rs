use super::fixtures::{TOOL, Workshop, explain_skip};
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
