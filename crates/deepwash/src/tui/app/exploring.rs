use std::path::PathBuf;

use deepwash_core::sanitize::clean_text;
use deepwash_core::scan::{EntryKind, FolderState};

use super::keys::Action;
use super::{App, Focus};
use crate::tui::explorer::{Arrival, ExplorerNews, ExplorerTask, Place, Walk};
use crate::tui::message::Effect;
use crate::tui::{text, view};

impl App {
    pub(super) fn start_exploring(&mut self) -> Vec<Effect> {
        if self.explorer.walk == Walk::NotStarted {
            return self.explore();
        }
        Vec::new()
    }

    fn explore(&mut self) -> Vec<Effect> {
        let task = self.explorer.start_walk();
        task.map(Effect::Explore).into_iter().collect()
    }

    pub(super) fn take_news_of_the_explorer(&mut self, news: ExplorerNews) -> Vec<Effect> {
        match news {
            ExplorerNews::Started(root) => {
                self.explorer.root.clone_from(&root);
                return vec![Effect::Explore(self.explorer.open(root, None))];
            }
            ExplorerNews::Opened { request, listing } => {
                match self.explorer.arrive(request, listing) {
                    Arrival::TooLate => return Vec::new(),
                    Arrival::Arrived => {}
                    Arrival::WentElsewhere(folder) => {
                        self.warn(text::say_gone(&clean_text(folder.as_os_str())));
                    }
                }
                let dropped = self.explorer.refresh_marks();
                if !dropped.is_empty() {
                    self.warn(text::say_dropped_marks(&dropped));
                }
            }
            ExplorerNews::Ended(Ok(walked)) => {
                self.explorer.finish_walk(walked);
                return vec![Effect::Explore(self.explorer.open_again())];
            }
            ExplorerNews::Ended(Err(failure)) if self.explorer.has_a_folder() => {
                self.explorer.walk = Walk::Ended;
                self.warn(text::say_walk_failed(&failure.message));
            }
            ExplorerNews::Ended(Err(failure)) => self.explorer.walk = Walk::Failed(failure),
            ExplorerNews::Revealed(Ok(())) => self.tell(text::SHOWN_IN_THE_FILE_MANAGER.into()),
            ExplorerNews::Revealed(Err(problem)) => self.warn(problem),
        }
        Vec::new()
    }

    pub(super) fn act_on_explorer(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::ScanAgain => return self.explore(),
            Action::Back if self.has_filter() => self.clear_filter(),
            Action::Back | Action::Left => return self.go_back_in_the_explorer(action),
            _ if !self.explorer.has_a_folder() => {}
            Action::Enter | Action::Right => return self.open_entry_at_cursor(),
            Action::Filter => self.type_filter(true),
            Action::Sort => {
                let page = self.explorer.page_mut();
                page.sort_next();
                let order = text::name_order_of_entries(page.order);
                self.tell(order.into());
            }
            Action::Tick => self.toggle_mark_at_cursor(),
            Action::TickNone => {
                let count = self.explorer.marks.clear();
                self.tell(text::say_unticked_many(count));
            }
            Action::ShowLargest => self.show_files(Place::Largest),
            Action::ShowOldest => self.show_files(Place::Oldest),
            Action::Reveal => return self.reveal_at_cursor(),
            Action::CopyPath => return self.copy_path_at_cursor(),
            _ => self.move_in_the_explorer(action),
        }
        Vec::new()
    }

    pub(super) fn move_in_the_explorer(&mut self, action: Action) {
        let page = view::count_lines_of_a_page(self);
        if let Some(distance) = action.find_distance(page) {
            self.explorer.page_mut().move_by(distance);
        }
    }

    fn go_back_in_the_explorer(&mut self, action: Action) -> Vec<Effect> {
        if self.explorer.place != Place::Folder {
            self.explorer.place = Place::Folder;
            return Vec::new();
        }
        match self.explorer.leave_folder() {
            Some(task) => vec![Effect::Explore(task)],
            None if action == Action::Left => {
                self.switch_focus();
                Vec::new()
            }
            None => self.go_home(),
        }
    }

    pub(super) fn open_entry_at_cursor(&mut self) -> Vec<Effect> {
        let Some((path, entry)) = self.explorer.find_at_cursor() else {
            return Vec::new();
        };
        let reason = text::explain_state(entry).unwrap_or_default();
        match entry.kind {
            EntryKind::Folder(FolderState::MountPoint { .. } | FolderState::Unreadable) => {
                self.warn(reason.into());
            }
            EntryKind::FolderNotWalked => self.tell(reason.into()),
            EntryKind::Folder(_) => {
                return vec![Effect::Explore(self.explorer.open(path, None))];
            }
            _ if self.explorer.place != Place::Folder => return self.open_folder_around(path),
            EntryKind::File | EntryKind::Link | EntryKind::Special => {
                self.tell(text::ONLY_A_FILE.into());
            }
        }
        Vec::new()
    }

    fn open_folder_around(&mut self, file: PathBuf) -> Vec<Effect> {
        let Some(folder) = file.parent() else {
            return Vec::new();
        };
        let name = file.file_name().map(Into::into);
        let task = self.explorer.open(folder.to_path_buf(), name);
        vec![Effect::Explore(task)]
    }

    pub(super) fn toggle_mark_at_cursor(&mut self) {
        let Some((_, entry)) = self.explorer.find_at_cursor() else {
            return;
        };
        if entry.shown.is_some() {
            self.explorer.toggle_mark();
        } else {
            let reason = text::explain_state(entry).unwrap_or(text::NOT_LOOKED_AT);
            self.warn(reason.into());
        }
    }

    fn show_files(&mut self, place: Place) {
        if !self.explorer.knows_the_largest {
            self.tell(text::WAIT_FOR_THE_WALK.into());
        } else if self.explorer.place == place {
            self.explorer.place = Place::Folder;
        } else {
            self.explorer.place = place;
        }
    }

    fn reveal_at_cursor(&mut self) -> Vec<Effect> {
        if !self.explorer.can_reveal {
            self.tell(text::NO_FILE_MANAGER.into());
            return Vec::new();
        }
        let found = self.explorer.find_at_cursor();
        let task = found.map(|(path, _)| ExplorerTask::Reveal(path));
        task.map(Effect::Explore).into_iter().collect()
    }

    fn copy_path_at_cursor(&mut self) -> Vec<Effect> {
        let Some((path, _)) = self.explorer.find_at_cursor() else {
            return Vec::new();
        };
        let shown = clean_text(path.as_os_str());
        if path.to_str() != Some(&*shown) {
            self.warn(text::NOT_COPIED.into());
            return Vec::new();
        }
        self.tell(text::say_copied(&shown));
        vec![Effect::Explore(ExplorerTask::Copy(shown))]
    }

    pub(super) fn click_in_the_explorer(&mut self, row: usize, is_on_the_box: bool) -> Vec<Effect> {
        self.focus = Focus::Panel;
        self.notice = None;
        if !self.explorer.page_mut().point_at(row) {
            return Vec::new();
        }
        if is_on_the_box {
            self.toggle_mark_at_cursor();
            return Vec::new();
        }
        let entry = self.explorer.find_at_cursor();
        let is_folder = entry.is_some_and(|(_, entry)| {
            matches!(
                entry.kind,
                EntryKind::Folder(_) | EntryKind::FolderNotWalked
            )
        });
        if is_folder {
            return self.open_entry_at_cursor();
        }
        Vec::new()
    }
}
