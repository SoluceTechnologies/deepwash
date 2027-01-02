use super::{NotUnderstood, Version, choose_newest, locate_page_of};

fn read(text: &str) -> Version {
    Version::read(text).unwrap_or_else(|| panic!("{text}"))
}

fn answer(names: &[&str]) -> Vec<u8> {
    let tags = names
        .iter()
        .map(|name| serde_json::json!({ "name": name, "commit": {} }));
    serde_json::to_vec(&tags.collect::<Vec<_>>()).unwrap()
}

fn choose(installed: &str, names: &[&str]) -> Result<String, NotUnderstood> {
    let newest = choose_newest(&answer(names), &read(installed));
    newest.map(|version| version.to_string())
}

#[test]
fn versions_are_compared_by_their_numbers_and_a_beta_comes_before_its_release() {
    let sorted = [
        "1.4.0",
        "1.10.0",
        "2.0.0-beta.2",
        "2.0.0-beta.10",
        "2.0.0",
        "2.0.1-beta.1",
        "2.0.1",
    ];
    for pair in sorted.windows(2) {
        assert!(read(pair[0]) < read(pair[1]), "{pair:?}");
    }
    for text in sorted {
        assert_eq!(read(text).to_string(), text);
    }
}

#[test]
fn an_answer_that_is_no_version_is_refused() {
    for text in [
        "",
        "2",
        "2.0",
        "2.0.0.0",
        "v2.0.0",
        "2.0.0 ",
        "02.0.0",
        "2.0.+1",
        "2.0.0-",
        "2.0.0-rc.1",
        "2.0.0-beta",
        "2.0.0-beta.",
        "2.0.0-beta.01",
        "2.0.0-beta.1-2",
        "2.0.0+build",
        "2.0.1234567",
        "2.0.0\n",
        "2.0.0\u{1b}[31m",
        "\u{662}.0.0",
    ] {
        assert_eq!(Version::read(text), None, "{text:?}");
        assert_eq!(choose("1.0.0", &[text]), Err(NotUnderstood), "{text:?}");
    }
    let installed = read("1.0.0");
    for other in [
        &b""[..],
        b"2.0.0",
        b"{}",
        b"[]",
        b"{\"message\":\"Moved Permanently\"}",
        b"<html>Log in</html>",
        b"[{\"tag\":\"2.0.0\"}]",
        b"[{\"name\":\"2.0.0\"}",
    ] {
        assert_eq!(choose_newest(other, &installed), Err(NotUnderstood));
    }
}

#[test]
fn a_beta_is_offered_only_to_a_beta() {
    let names = ["1.4.0", "2.0.0-beta.3", "nightly", "2.0.0-beta.2"];
    assert_eq!(choose("1.3.0", &names).unwrap(), "1.4.0");
    assert_eq!(choose("2.0.0-beta.1", &names).unwrap(), "2.0.0-beta.3");
    assert_eq!(choose("1.3.0", &["2.0.0-beta.3"]), Err(NotUnderstood));
    assert_eq!(
        choose("2.0.0-beta.9", &["2.0.0", "2.0.0-beta.9"]).unwrap(),
        "2.0.0"
    );
}

#[test]
fn the_page_holds_the_strict_form_only() {
    let page = locate_page_of(&read("2.0.0-beta.1"));
    assert!(page.ends_with("/releases/tag/2.0.0-beta.1"), "{page}");
}
