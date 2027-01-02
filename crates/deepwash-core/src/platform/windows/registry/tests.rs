use super::{list_registry_values, read_registry};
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

#[test]
fn every_value_of_a_key_is_listed_and_a_missing_key_is_none() {
    let key = format!(r"{VERSIONS}\CurrentVersion");
    let values = list_registry_values(RegistryView::Machine64, &key).unwrap();
    let values = values.unwrap();
    let find = |name: &str| values.iter().find(|value| value.name == name).unwrap();
    assert!(find("ProductName").text.is_some());
    assert_eq!(find("CurrentMajorVersionNumber").text, None);
    let missing = list_registry_values(RegistryView::User, r"SOFTWARE\Deepwash no such key");
    assert_eq!(missing.unwrap(), None);
}
