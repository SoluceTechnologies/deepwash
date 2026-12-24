use crate::support::MadeUpHome;
#[cfg(unix)]
use crate::support::is_there;

#[cfg(unix)]
#[test]
fn escape_sequences_in_names_are_neutralised() {
    let home = MadeUpHome::new();
    let acting = "evil\x1b[31m\n[x] fake\u{9b}";
    let misleading = "gpj\u{202e}exe";
    let refused = home.create_project_of(acting, 30, 3_000_000);
    let removed = home.create_project(misleading);
    home.write_config("\"\\u001b[2J\" = 1");
    let harmful = ['\x1b', '\u{9b}', '\u{202e}'];
    let check = |text: &str| assert!(!text.contains(harmful), "{text:?}");
    let preview = home.run(&["purge"]);
    check(&preview.results);
    check(&preview.messages);
    assert!(preview.results.contains("%1B[31m%0A[x] fake"));
    let output = home.command().args(["purge", "--json"]).output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    check(&text);
    let document: serde_json::Value = serde_json::from_str(&text).unwrap();
    for (list, name) in [("skipped", acting), ("items", misleading)] {
        let path = document[list][0]["path"].as_str().unwrap();
        assert!(path.contains(name), "{path:?}");
    }
    check(&home.run(&["purge", "--apply"]).results);
    assert!(is_there(&refused));
    assert!(!is_there(&removed));
    let history = home.run(&["history"]);
    assert!(history.results.contains("gpj%E2%80%AEexe"));
    check(&history.results);
}

#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_unicode_is_shown_without_ambiguity() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let home = MadeUpHome::new();
    let target = home.create_project(OsStr::from_bytes(b"caf\xe9"));
    let (_, document) = home.run_json(&["purge"]);
    let item = &document["items"][0];
    assert_eq!(item["path"], serde_json::Value::Null);
    let id = item["id"].as_str().unwrap();
    assert!(id.contains("caf%E9"), "{id}");
    assert_eq!(home.run(&["purge", "--apply", "--exclude", id]).code, 0);
    assert!(is_there(&target));
    let ran = home.run(&["purge", "--apply", "--select", id]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(!is_there(&target));
    assert!(home.run(&["history"]).results.contains("caf%E9"));
}

#[test]
fn a_home_with_a_space_and_an_accent_is_shown_as_it_is() {
    let home = MadeUpHome::new();
    home.create_project("projet été");
    let ran = home.run(&["purge"]);
    assert!(ran.results.contains("Zoé Martin"), "{}", ran.results);
    assert!(ran.results.contains("projet été"), "{}", ran.results);
}
