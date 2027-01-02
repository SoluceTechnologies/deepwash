use std::path::Path;

use deepwash_core::model::{State, Tool};
use deepwash_core::sanitize::escape_text;

use super::App;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer<'path> {
    pub tool: Tool,
    pub folder: &'path Path,
}

impl App {
    pub fn find_offer<'path>(&self, path: &'path Path) -> Option<Offer<'path>> {
        path.ancestors().find_map(|folder| {
            let id = escape_text(folder.as_os_str());
            let mut tools = Tool::IN_THE_OVERVIEW.iter().copied();
            let tool = tools.find(|tool| self.is_offered_by(*tool, &id, folder))?;
            Some(Offer { tool, folder })
        })
    }

    fn is_offered_by(&self, tool: Tool, id: &str, folder: &Path) -> bool {
        let list = self.list_of(tool);
        let position = list.ticks.find(id).filter(|_| list.is_ready());
        let item = position.and_then(|position| list.findings.plan.items.get(position));
        item.is_some_and(|item| item.state == State::Available && item.find_path() == Some(folder))
    }
}
