use super::{FILE, LEFT_OUT, accept, refuse, write_rule};
use crate::rules::RuleBook;

#[test]
fn two_rules_with_one_id_are_refused() {
    let rule = write_rule(&[]);
    let twice = format!("{rule}{rule}");
    let other = "rules/other.toml";
    for (files, first) in [
        (&[(FILE, twice.as_str())][..], FILE),
        (&[(other, rule.as_str()), (FILE, rule.as_str())], other),
    ] {
        let refusal = RuleBook::read(files).unwrap_err().to_string();
        assert!(refusal.starts_with(FILE), "{refusal}");
        assert!(refusal.contains("rule 'tool-cache'"), "{refusal}");
        assert!(
            refusal.contains(&format!("{first} already holds")),
            "{refusal}"
        );
    }
}

#[test]
fn two_paths_of_one_rule_never_reach_the_same_folder() {
    for (first, second) in [
        ("~/.tool/*", "~/.tool/settings/*"),
        ("~/.tool/settings/*", "~/.tool/*"),
        ("~/.tool/*", "~/.tool/settings"),
        ("~/.tool/a/*", "~/.tool/a/settings/logs/*"),
        ("~/.tool/cache", "~/.tool/cache"),
        ("~/.tool/cache", "~/.tool/cache/data"),
        ("~/.tool/*/cache", "~/.tool/one/*"),
        ("~/.tool/*/cache", "~/.tool/one/cache"),
        ("~/.tool/*", "~/.tool/one/cache"),
        ("~/.tool/*/*", "~/.tool/one/*/cache"),
    ] {
        let paths = format!("['{first}', '{second}']");
        refuse(&[("paths.linux", &paths)], "can reach the same folder");
    }
    let other_case = "['~/.tool/cache', '~/.tool/Cache']";
    refuse(&[("paths.macos", other_case)], "can reach the same folder");
    refuse(
        &[("paths.windows", other_case)],
        "can reach the same folder",
    );
    accept(&[("paths.linux", other_case)]);
    let browser = [
        "'~/.config/google-chrome/*/Cache'",
        "'~/.config/google-chrome/*/Code Cache'",
        "'~/.config/google-chrome/ShaderCache'",
    ];
    accept(&[("paths.linux", &format!("[{}]", browser.join(", ")))]);
    let [profile, _, shared] = browser;
    accept(&[("paths.linux", &format!("[{shared}, {profile}]"))]);
    accept(&[
        ("paths.linux", "['~/.tool/*/cache', '~/.tool/*/logs']"),
        ("paths.macos", "['~/.tool/*/cache']"),
    ]);
}

#[test]
fn two_rules_of_one_system_never_hold_the_same_path() {
    let read = |system: &str, first: &str, second: &str| {
        let key = format!("paths.{system}");
        let [first, second] = [first, second].map(|path| format!("['{path}']"));
        let first = write_rule(&[("paths.linux", LEFT_OUT), (&key, &first)]);
        let second = [
            ("id", "'other'"),
            ("paths.linux", LEFT_OUT),
            (&key, &second),
        ];
        let second = write_rule(&second);
        RuleBook::read(&[("rules/first.toml", &first), (FILE, &second)])
    };
    for (system, first, second) in [
        ("linux", "~/.tool/cache", "~/.tool/cache"),
        ("linux", "~/.tool/*", "~/.tool/*"),
        ("macos", "~/.tool/cache", "~/.tool/Cache"),
    ] {
        let refusal = read(system, first, second).unwrap_err().to_string();
        assert!(refusal.starts_with(FILE), "{refusal}");
        assert!(refusal.contains("rule 'other'"), "{refusal}");
        assert!(
            refusal.contains("'tool-cache' of rules/first.toml"),
            "{refusal}"
        );
    }
    for (first, second) in [
        ("~/.tool/cache", "~/.tool/Cache"),
        ("~/.tool/cache", "~/.tool/cache/data"),
        ("~/.tool/*", "~/.tool/cache"),
    ] {
        read("linux", first, second).unwrap();
    }
    let text = [
        write_rule(&[]),
        write_rule(&[
            ("id", "'other'"),
            ("paths.linux", LEFT_OUT),
            ("paths.macos", "['~/.cache/tool']"),
        ]),
    ];
    RuleBook::read(&[(FILE, &text.concat())]).unwrap();
}
