use super::read_registry;
use crate::applications::RegistryView;

const VERSIONS: &str = r"SOFTWARE\Microsoft\Windows NT";

#[test]
fn texts_and_numbers_are_read_and_a_missing_value_is_left_out() {
    let names = ["ProductName", "CurrentMajorVersionNumber", "NoSuchValue"];
    let subkeys = read_registry(RegistryView::Machine64, VERSIONS, &names).unwrap();
    let mut subkeys = subkeys.iter();
    let version = subkeys.find(|key| key.name == "CurrentVersion").unwrap();
    assert_eq!(version.problem, None);
    assert!(version.find_text("ProductName").is_some());
    let major = version.find_number("CurrentMajorVersionNumber");
    assert!(major.is_some_and(|major| major >= 10));
    assert_eq!(version.texts.len() + version.numbers.len(), 2);
}

#[test]
fn a_key_that_is_not_there_holds_nothing() {
    for view in [
        RegistryView::Machine64,
        RegistryView::Machine32,
        RegistryView::User,
    ] {
        let subkeys = read_registry(view, r"SOFTWARE\Deepwash no such key", &[]).unwrap();
        assert!(subkeys.is_empty());
    }
}
