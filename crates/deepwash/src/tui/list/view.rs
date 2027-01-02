use deepwash_core::model::Plan;

use super::rows::{
    Grouping, Row, Sort, is_matched, put_applications_in_rows, put_families_above,
    put_titles_between,
};
use crate::run::hold_applications;
use crate::tui::home::Home;

#[derive(Debug, Default)]
pub struct View {
    pub rows: Vec<Row>,
    pub cursor: usize,
    pub first_row: usize,
    pub filter: String,
    pub is_typing_filter: bool,
    pub sort: Sort,
    pub grouping: Grouping,
    pub home: Home,
    remembered_id: Option<String>,
    has_moved: bool,
    is_pointed_at: bool,
}

impl View {
    pub fn sorted_by(sort: Sort) -> Self {
        Self {
            sort,
            ..Self::default()
        }
    }

    pub fn iterate_positions(&self) -> impl Iterator<Item = usize> {
        self.rows.iter().filter_map(|row| match row {
            Row::Item(position) => Some(*position),
            Row::Title(_) | Row::Family(_) => None,
        })
    }

    pub fn find_position(&self) -> Option<usize> {
        match self.rows.get(self.cursor) {
            Some(Row::Item(position)) => Some(*position),
            Some(Row::Title(_) | Row::Family(_)) | None => None,
        }
    }

    pub fn remember_item(&mut self, plan: &Plan) {
        let item = self
            .find_position()
            .and_then(|position| plan.items.get(position));
        if self.has_moved
            && let Some(item) = item
        {
            self.remembered_id = Some(item.id.clone());
        }
    }

    pub fn clear_rows(&mut self) {
        self.rows.clear();
        self.cursor = 0;
        self.first_row = 0;
        self.has_moved = false;
    }

    pub fn append_last(&mut self, plan: &Plan) {
        let Some(item) = plan.items.last() else {
            return;
        };
        if !is_matched(item, &self.read_filter()) {
            return;
        }
        self.rows.push(Row::Item(plan.items.len() - 1));
        if !self.has_moved && self.remembered_id.as_ref() == Some(&item.id) {
            self.cursor = self.rows.len() - 1;
        }
    }

    pub fn show(&mut self, plan: &Plan) {
        if self.has_moved {
            self.remember_item(plan);
        }
        self.arrange(plan);
        self.has_moved = false;
        let remembered = self.remembered_id.take();
        let position = remembered.and_then(|id| plan.items.iter().position(|item| item.id == id));
        match position {
            Some(position) => self.go_to_position(position),
            None => self.go_to_row(0),
        }
    }

    pub fn change_order(&mut self, plan: &Plan) {
        let position = self.find_position();
        self.arrange(plan);
        match position {
            Some(position) => self.go_to_position(position),
            None => self.go_to_row(0),
        }
    }

    fn read_filter(&self) -> String {
        self.home.write_in_full(&self.filter).to_lowercase()
    }

    fn arrange(&mut self, plan: &Plan) {
        let wanted = self.read_filter();
        let items = plan.items.iter().enumerate();
        let matched = items.filter(|(_, item)| is_matched(item, &wanted));
        let mut positions: Vec<usize> = matched.map(|(position, _)| position).collect();
        if hold_applications(&plan.items) {
            self.rows = put_applications_in_rows(plan, &positions, self.sort);
            return;
        }
        self.sort.order(plan, &mut positions);
        self.rows = if self.sort == Sort::Grouped {
            put_families_above(plan, put_titles_between(plan, &positions, self.grouping))
        } else {
            positions.into_iter().map(Row::Item).collect()
        };
    }

    fn go_to_position(&mut self, position: usize) {
        let wanted = Row::Item(position);
        let row = self.rows.iter().position(|row| *row == wanted);
        self.go_to_row(row.unwrap_or(0));
        self.has_moved |= row.is_some();
    }

    pub fn move_by(&mut self, count: isize) {
        self.is_pointed_at = false;
        self.has_moved = true;
        let wanted = self.cursor.saturating_add_signed(count);
        let last = self.rows.len().saturating_sub(1);
        if count < 0 {
            let mut above = (0..=wanted.min(last)).rev();
            let found = above.find(|row| self.is_item(*row));
            self.cursor = found.or_else(|| self.find_item_from(0)).unwrap_or(0);
        } else {
            let below = self.find_item_from(wanted.min(last));
            self.cursor = below.unwrap_or(self.cursor);
        }
    }

    pub fn point_at(&mut self, row: usize) -> bool {
        let is_item = self.is_item(row);
        if is_item {
            self.cursor = row;
            self.has_moved = true;
            self.is_pointed_at = true;
        }
        is_item
    }

    fn go_to_row(&mut self, row: usize) {
        self.is_pointed_at = false;
        self.cursor = self.find_item_from(row).unwrap_or(0);
    }

    pub fn keep_cursor_in_sight(&mut self, height: usize) {
        let highest_first_row = self.rows.len().saturating_sub(height);
        let above = (0..self.cursor).rev();
        let titles = above.take_while(|row| !self.is_item(*row)).count();
        let needed = if titles < height && !self.is_pointed_at {
            self.cursor - titles
        } else {
            self.cursor
        };
        if self.first_row > needed {
            self.first_row = needed;
        }
        if self.cursor >= self.first_row.saturating_add(height) {
            self.first_row = (self.cursor + 1).saturating_sub(height);
        }
        self.first_row = self.first_row.min(highest_first_row);
    }

    fn find_item_from(&self, row: usize) -> Option<usize> {
        (row..self.rows.len()).find(|row| self.is_item(*row))
    }

    fn is_item(&self, row: usize) -> bool {
        matches!(self.rows.get(row), Some(Row::Item(_)))
    }
}
