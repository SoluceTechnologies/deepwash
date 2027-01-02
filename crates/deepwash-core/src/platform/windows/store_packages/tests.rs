use super::read_store_packages;

#[test]
fn every_store_package_of_this_computer_tells_what_it_is() {
    for package in read_store_packages().unwrap() {
        assert!(package.family.contains('_'), "{}", package.family);
        assert!(package.full_name.contains('_'), "{}", package.family);
        assert!(package.version.is_some(), "{}", package.family);
        let answer = package.is_signed_as_a_part_of_windows;
        assert!(answer.is_some(), "{}", package.family);
    }
}
