use super::fixtures::{TOOL, Workshop, set_age};
use crate::model::Filters;
use crate::platform::MadeUpProgram;

#[test]
fn an_item_ticked_by_hand_is_refused_only_for_what_refuses_it_in_the_scan() {
    let rule = format!(
        "{TOOL}\nrisk = 'costly'\ncaution = 'Slow'\nmin_age_days = 10\nskip_if_running = ['tool']"
    );
    let mut workshop = Workshop::new(&[("tool", &rule)]);
    let file = workshop.write(".cache/tool/entry");
    let item = workshop.find_only();
    assert!(!item.preselected);
    set_age(&file, 0);
    workshop.ask_guard(&item).unwrap();
    workshop.programs = vec![MadeUpProgram::named("tool")];
    workshop.refuse(&item, "is running");
    workshop.programs.clear();
    workshop.filters = Filters {
        min_size: None,
        older_than: Some(5),
    };
    workshop.refuse(&item, "the size or the age");
}

#[test]
fn unknown_programs_refuse_what_was_ticked_by_hand_too() {
    let mut workshop = Workshop::new(&[("tool", TOOL)]);
    workshop.write(".cache/tool/entry");
    workshop.are_programs_unknown = true;
    let item = workshop.find_only();
    assert!(!item.preselected);
    workshop.refuse(&item, "could not be listed");
}
