use super::templates::refuse_application;
use super::{accept, refuse};

#[test]
fn an_id_is_lowercase_words_joined_by_dashes() {
    for id in [
        "",
        "-",
        "Npm",
        "npm_cache",
        "npm cache",
        "npm--cache",
        "-npm",
        "npm-",
        "npm/a",
        "caché",
    ] {
        refuse(&[("id", &format!("'{id}'"))], "is not an id");
    }
    for id in ["npm", "npm-cache", "7zip-cache", "python3-pip"] {
        assert_eq!(accept(&[("id", &format!("'{id}'"))]).id, id);
    }
}

#[test]
fn a_source_is_a_secure_address_or_an_observation() {
    for source in [
        "http://example.org/cache",
        "https://",
        "https:///cache",
        "https://example/cache",
        "https://example.org/a b",
        "example.org/cache",
        "the manual",
        "observed: Slack",
        "observed: Slack, Linux, 2027-01-10",
        "observed: Slack 4.41, Linux",
        "observed: Slack 4.41, BeOS, 2027-01-10",
        "observed: Slack 4.41, Linux, 2027-13-10",
        "observed: Slack 4.41, Linux, January",
        "observed: 4.41, Linux, 2027-01-10",
        "Observed: Slack 4.41, Linux, 2027-01-10",
    ] {
        refuse(&[("source", &format!("'{source}'"))], "is not a source");
    }
    for source in [
        "https://example.org",
        "https://example.org/cache#place",
        "observed: Slack 4.41, Linux, 2027-01-10",
        "observed: Visual Studio Code 1.99, macOS, 2027-01-10",
        "observed: Slack 4.41, Windows, 2027-01-10",
    ] {
        accept(&[("source", &format!("'{source}'"))]);
    }
}

#[test]
fn a_rule_may_name_several_sources() {
    let page = "https://example.org/cache";
    let observation = "observed: Slack 4.41, Linux, 2027-01-10";
    let both = format!("['{page}', '{observation}']");
    assert_eq!(accept(&[("source", &both)]).sources, [page, observation]);
    for (sources, expected) in [
        (format!("['{page}', 'the manual']"), "is not a source"),
        (format!("['{page}', '{page}']"), "stands twice"),
        ("[]".to_string(), "names no source"),
        ("3".to_string(), "one text or a list of texts"),
        (
            "['https://example.org', 3]".to_string(),
            "one text or a list of texts",
        ),
    ] {
        refuse(&[("source", &sources)], expected);
    }
}

#[test]
fn a_program_is_named_without_exe() {
    for name in ["tool.exe", "Tool.EXE", "Tool Helper.Exe"] {
        let names = format!("['good', '{name}']");
        refuse(&[("skip_if_running", &names)], "Write it without '.exe'");
        refuse_application(&[("skip_if_running", &names)], "Write it without '.exe'");
    }
    accept(&[("skip_if_running", "['tool.executor', 'exe']")]);
    accept(&[
        ("paths.linux", "['~/.cache/tool/*']"),
        ("keep", "['tool.exe']"),
    ]);
}

#[test]
fn names_that_could_match_nothing_are_refused() {
    let star = ("paths.linux", "['~/.cache/tool/*']");
    for key in ["keep", "proof", "skip_if_running"] {
        for name in [
            "",
            " ",
            "a/b",
            r"a\b",
            "*",
            "a*",
            ".",
            "..",
            "a?",
            "a<",
            "a>",
            "a|",
            "a\"",
            "a:b",
            "%a%",
            "a\u{200b}",
            "\u{17f}ettings",
            "a\u{a0}b",
            "caché",
        ] {
            let names = format!("['good', '{name}']");
            refuse(&[star, (key, &names)], "is not a plain name");
        }
    }
}
