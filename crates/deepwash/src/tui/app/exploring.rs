use std::path::PathBuf;

use deepwash_core::sanitize::clean_text;
use deepwash_core::scan::{EntryKind, FolderState};

use super::keys::Action;
use super::{App, Notice, OverlayKind};
use crate::run::PROTECTED_FOLDERS_AWAITED;
use crate::tui::explorer::{Arrival, ExplorerNews, ExplorerTask, Place, Walk};
use crate::tui::message::{Effect, Screen, Stage};
use crate::tui::{text, view};

impl App {
    pub(super) fn start_exploring(&mut self) -> Vec<Effect> {
        if self.explorer.walk == Walk::NotStarted || self.explorer.is_outdated {
            return self.explore();
        }
        Vec::new()
    }

    pub(super) fn explore(&mut self) -> Vec<Effect> {
        vec![Effect::Explore(self.explorer.start_walk())]
    }

    pub(super) fn take_news_of_the_explorer(&mut self, news: ExplorerNews) -> Vec<Effect> {
        match news {
            ExplorerNews::Started { walk, .. } | ExplorerNews::Ended { walk, .. }
                if !self.explorer.is_about(walk) => {}
            ExplorerNews::Started { root, .. } => {
                self.explorer.root.clone_from(&root);
                return vec![Effect::Explore(self.explorer.open(root, None))];
            }
            ExplorerNews::Opened { request, listing } => {
                match self.explorer.arrive(request, listing) {
                    Arrival::TooLate => return Vec::new(),
                    Arrival::Arrived => {}
                    Arrival::WentElsewhere(folder) => {
                        let gone = text::say_gone(&clean_text(folder.as_os_str()));
                        self.tell_in_the_explorer(gone, true);
                    }
                }
                let dropped = self.explorer.refresh_marks();
                self.name_dropped_marks(&dropped);
            }
            ExplorerNews::Ended {
                outcome: Ok(walked),
                ..
            } => {
                let dropped = self.explorer.finish_walk(walked);
                self.name_dropped_marks(&dropped);
                return vec![Effect::Explore(self.explorer.open_again())];
            }
            ExplorerNews::Ended {
                outcome: Err(failure),
                ..
            } => {
                if self.explorer.knows_the_largest {
                    self.explorer.walk = Walk::Ended;
                    let problem = text::say_walk_failed(&failure.message);
                    self.tell_in_the_explorer(problem, true);
                } else {
                    self.explorer.walk = Walk::Failed(failure);
                }
            }
            ExplorerNews::Judged { mark, answer } => self.take_answer_about(&mark, answer),
            ExplorerNews::GateWaits => {
                self.tell_in_the_explorer(PROTECTED_FOLDERS_AWAITED.into(), false);
            }
            ExplorerNews::Revealed(Ok(())) => {
                self.tell_in_the_explorer(text::SHOWN_IN_THE_FILE_MANAGER.into(), false);
            }
            ExplorerNews::Revealed(Err(problem)) => self.tell_in_the_explorer(problem, true),
        }
        Vec::new()
    }

    fn name_dropped_marks(&mut self, dropped: &[String]) {
        if !dropped.is_empty() {
            self.tell_in_the_explorer(text::say_dropped_marks(dropped), true);
        }
    }

    pub(super) fn tell_in_the_explorer(&mut self, text: String, is_problem: bool) {
        let is_shown = self.screen == Screen::Analyze && self.stage == Stage::List;
        let place = if is_shown {
            &mut self.notice
        } else {
            &mut self.notice_for_the_explorer
        };
        let earlier = place.take().filter(|earlier| earlier.is_problem);
        *place = Some(match earlier {
            Some(earlier) => Notice {
                text: format!("{} {text}", earlier.text),
                is_problem: true,
            },
            None => Notice { text, is_problem },
        });
    }

    pub(super) fn act_on_explorer(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::ScanAgain => return self.explore(),
            Action::Back if self.has_filter() => self.clear_filter(),
            Action::Back | Action::Left => return self.go_back_in_the_explorer(action),
            _ if !self.explorer.has_a_folder() => {}
            Action::Tick | Action::TickNone | Action::MoveToTrash if self.explorer.is_walking() => {
                self.tell(text::WAIT_FOR_EVERY_FOLDER.into());
            }
            Action::Enter
            | Action::Right
            | Action::Tick
            | Action::Reveal
            | Action::CopyPath
            | Action::Messages
                if self.explorer.is_opening() => {}
            Action::Enter | Action::Right => return self.open_entry_at_cursor(),
            Action::Filter if self.explorer.is_leaving() => self.explorer.type_ahead(),
            Action::Sort if self.explorer.is_leaving() => {
                let order = self.explorer.sort_ahead();
                self.tell(text::name_order_of_entries(order).into());
            }
            Action::Filter => self.type_filter(true),
            Action::Sort => {
                let page = self.explorer.page_mut();
                page.sort_next();
                let order = text::name_order_of_entries(page.order);
                self.tell(order.into());
            }
            Action::Tick => return self.toggle_mark_at_cursor(),
            Action::MoveToTrash => self.review_marks(),
            Action::TickNone => {
                let count = self.explorer.marks.clear();
                self.tell(text::say_unticked_many(count, self.choose_way_out()));
            }
            Action::TickAll => self.tell(text::NO_SELECT_ALL_IN_THE_EXPLORER.into()),
            Action::Keep => self.tell(text::NO_KEEP_LIST_IN_THE_EXPLORER.into()),
            Action::GroupByProject => self.tell(text::NO_GROUPS_IN_THE_EXPLORER.into()),
            Action::ShowLargest => self.show_files(Place::Largest),
            Action::ShowOldest => self.show_files(Place::Oldest),
            Action::Reveal => return self.reveal_at_cursor(),
            Action::CopyPath => return self.copy_path_at_cursor(),
            Action::Messages => {
                if self.explorer.find_at_cursor().is_some() {
                    self.open_overlay(OverlayKind::Details);
                }
            }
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
        match entry.kind {
            EntryKind::Folder(FolderState::MountPoint { .. } | FolderState::Unreadable) => {
                let reason = text::explain_entry(&path, entry, false);
                self.warn(reason.unwrap_or_default());
            }
            EntryKind::FolderNotWalked => {
                let is_walking = self.explorer.is_walking();
                let reason = text::explain_entry(&path, entry, is_walking);
                self.tell(reason.unwrap_or_default());
            }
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
}
