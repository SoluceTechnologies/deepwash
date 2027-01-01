use deepwash_core::model::Tool;

use super::ToolMap;

#[test]
fn each_tool_has_a_value_of_its_own() {
    let mut names = ToolMap::build(|tool| tool.name().to_string());
    for tool in Tool::ALL {
        assert_eq!(names.of(tool), tool.name());
        names.of_mut(tool).push_str(" changed");
        let changed = Tool::ALL
            .iter()
            .filter(|other| names.of(**other).ends_with("changed"));
        assert_eq!(changed.copied().collect::<Vec<_>>(), [tool]);
        *names.of_mut(tool) = tool.name().into();
    }
}
