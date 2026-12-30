use crate::support::{MadeUpHome, create_file, is_there};

const ACTIVE: &str = "its project changed in the last 7 days";

#[test]
fn old_output_of_an_active_project_is_listed_unticked_and_goes_only_when_named() {
    let home = MadeUpHome::new();
    let quiet = home.create_project("quiet");
    let active = home.create_project("active");
    create_file(&active.with_file_name("src").join("main.rs"), 1, 10);
    let shown = home.run(&["purge"]);
    assert!(shown.results.contains(ACTIVE), "{}", shown.results);
    assert!(shown.results.contains("30 days"), "{}", shown.results);
    let id = home.identify(&active);
    let (_, document) = home.run_json(&["purge"]);
    let items = document["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{document}");
    for item in items {
        let is_active = item["id"] == id.as_str();
        assert_eq!(item["ticked"], !is_active, "{item}");
        let reasons = item["reasons_not_ticked"].to_string();
        assert_eq!(reasons.contains(ACTIVE), is_active, "{item}");
    }
    assert_eq!(home.run(&["purge", "--apply", "--yes"]).code, 0);
    assert!(is_there(&active));
    assert!(!is_there(&quiet));
    let ran = home.run(&["purge", "--apply", "--yes", "--select", &id]);
    assert_eq!(ran.code, 0, "{}{}", ran.results, ran.messages);
    assert!(!is_there(&active));
}
