use super::{AfterDenial, choose_after_denial};

#[test]
fn only_a_read_only_file_with_one_name_loses_its_attribute() {
    assert_eq!(
        choose_after_denial(true, Some(1)),
        AfterDenial::ClearReadOnly
    );
}

#[test]
fn a_read_only_file_with_other_names_is_left_alone() {
    for links in [Some(2), Some(40), Some(0), None] {
        assert_eq!(
            choose_after_denial(true, links),
            AfterDenial::LeaveSharedFile
        );
    }
}

#[test]
fn a_denial_with_another_cause_is_reported() {
    for links in [Some(1), Some(2), None] {
        assert_eq!(choose_after_denial(false, links), AfterDenial::Report);
    }
}
