use super::computer::{TestComputer, assert_needed, assert_not_needed, assert_unknown};
use crate::upkeep::checks::linux::fonts::check;

const FONTS: &str = "usr/share/fonts/acme";
const CACHE: &str = "var/cache/fontconfig/0a1b-le64.cache-9";

fn add_fonts(computer: &TestComputer, changed: u64) {
    computer.write(&format!("{FONTS}/acme.ttf"), "");
    computer.change_date(FONTS, changed);
    computer.change_date("usr/share/fonts", 30);
}

fn add_cache(computer: &TestComputer, place: &str, written: u64) {
    computer.write(place, "");
    computer.change_date(place, written);
}

#[test]
fn a_young_cache_is_not_needed() {
    let computer = TestComputer::new();
    add_fonts(&computer, 9);
    add_cache(&computer, CACHE, 3);
    assert_not_needed(&computer.check(check));
}

#[test]
fn a_cache_older_than_what_it_describes_is_needed() {
    let computer = TestComputer::new();
    add_fonts(&computer, 3);
    add_cache(&computer, CACHE, 9);
    assert_needed(&computer.check(check), &[]);
    let own = "home/lena/.cache/fontconfig/0a1b-le64.cache-9";
    add_cache(&computer, own, 1);
    assert_not_needed(&computer.check(check));
}

#[test]
fn fonts_without_a_cache_or_with_a_wrong_date_are_unknown() {
    let mut computer = TestComputer::new();
    add_fonts(&computer, 3);
    assert_unknown(&computer.check(check));
    add_cache(&computer, CACHE, 9);
    computer.now -= std::time::Duration::from_secs(5 * 86_400);
    assert_unknown(&computer.check(check));
}

#[test]
fn a_computer_without_fonts_needs_no_list() {
    assert_not_needed(&TestComputer::new().check(check));
}

#[test]
fn fonts_on_a_server_are_never_asked() {
    let mut computer = TestComputer::new();
    add_fonts(&computer, 3);
    add_cache(&computer, CACHE, 9);
    computer.mount_a_server("usr/share/fonts/team");
    assert_unknown(&computer.check(check));
}
