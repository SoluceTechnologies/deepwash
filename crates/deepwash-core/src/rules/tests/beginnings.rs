use super::{accept, refuse};

#[test]
fn a_rule_names_the_beginnings_that_hold_it_back() {
    let rule = accept(&[("unless_it_holds", "['patch', 'mcp-']")]);
    assert_eq!(rule.unless_it_holds, ["patch", "mcp-"]);
    assert!(accept(&[]).unless_it_holds.is_empty());
}

#[test]
fn a_beginning_that_is_empty_or_more_than_a_name_is_refused() {
    for beginning in [
        "", " ", "patch/", "a\\b", "*", "patch*", "pa?ch", "é", " patch",
    ] {
        let list = format!("['mcp-', '{beginning}']");
        refuse(
            &[("unless_it_holds", &list)],
            "is not the beginning of a name",
        );
    }
}

#[test]
fn a_beginning_needs_a_path() {
    let of_a_command = [
        ("paths.linux", ""),
        ("owner", "'uv-cache-clean'"),
        ("unless_it_holds", "['patch']"),
    ];
    refuse(&of_a_command, "it names no path");
}
