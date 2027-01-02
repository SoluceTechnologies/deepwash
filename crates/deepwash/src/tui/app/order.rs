use deepwash_core::model::Tool;

use super::App;
use crate::out::way_out::WayOut;
use crate::tui::list::Grouping::{ByKind, ByProject};
use crate::tui::list::Sort;
use crate::tui::text;

impl App {
    pub fn choose_way_out(&self) -> WayOut {
        let tool = self.screen.find_tool();
        tool.map_or(WayOut::default(), WayOut::of)
    }

    pub(super) fn sort(&mut self) {
        let Some(list) = self.find_list_mut().filter(|list| !list.is_scanning()) else {
            return;
        };
        if WayOut::of(list.tool).is_about_tasks() {
            return;
        }
        list.view.sort = list.view.sort.choose_next(list.tool);
        list.view.change_order(&list.findings.plan);
        let order = list.view.sort;
        self.tell(text::name_order(order).into());
    }

    pub(super) fn group_by_project(&mut self) {
        let Some(list) = self.find_list_mut().filter(|list| !list.is_scanning()) else {
            return;
        };
        match list.tool {
            Tool::Docker => {}
            Tool::Purge => return self.tell(text::GROUPED_BY_PROJECT_ALREADY.into()),
            Tool::Clean => return self.tell(text::GROUPED_BY_APPLICATION_ALREADY.into()),
            Tool::Installer => return self.tell(text::GROUPED_BY_FOLDER_ALREADY.into()),
            Tool::Uninstall => return self.tell(text::APPLICATIONS_ARE_ONE_LIST.into()),
            Tool::Analyze | Tool::Optimize => return,
        }
        let is_by_project = list.view.sort == Sort::Grouped && list.view.grouping == ByProject;
        list.view.grouping = if is_by_project { ByKind } else { ByProject };
        list.view.sort = Sort::Grouped;
        list.view.change_order(&list.findings.plan);
        let grouped = if is_by_project {
            text::GROUPED_BY_KIND
        } else {
            text::GROUPED_BY_PROJECT
        };
        self.tell(grouped.into());
    }
}
