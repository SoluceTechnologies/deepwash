use std::path::PathBuf;
use std::sync::Arc;

use deepwash_core::exec::{ApplyEvent, Report};
use deepwash_core::model::Tool;

use super::App;
use super::keys::Action;
use crate::exit::Failure;
use crate::out::way_out::WayOut;
use crate::run::Findings;
use crate::tui::message::{Effect, NotStarted, Screen, Stage};
use crate::tui::removal::Removal;
use crate::tui::{text, view};

impl App {
    pub fn find_shown_findings(&self) -> Option<&Findings> {
        let removal = self.removal.as_ref();
        match removal.filter(|_| self.stage != Stage::List) {
            Some(removal) => Some(&removal.approved.findings),
            None => self.find_list().map(|list| &*list.findings),
        }
    }

    pub(super) fn go_to_stage(&mut self, stage: Stage) {
        self.stage = stage;
        self.pace.note_new_page();
    }

    pub(super) fn open_review(&mut self) {
        let Some(list) = self.find_list() else {
            return;
        };
        if list.ticks.count() == 0 {
            let way_out = WayOut::of(list.tool);
            self.tell(way_out.say_that_there_is_nothing_to_review().into());
            return;
        }
        self.removal = Some(Removal::review(
            list.tool,
            Arc::clone(&list.findings),
            Arc::default(),
            self.theme.symbols.choose_painter(),
        ));
        self.go_to_stage(Stage::Review);
    }

    pub(super) fn act_on_review(&mut self, action: Action) {
        match action {
            Action::Back | Action::Left => self.leave_removal(),
            Action::Enter if self.pace.is_last_press_deliberate() => {
                if let Some(removal) = &mut self.removal {
                    removal.prepare_question();
                }
                self.go_to_stage(Stage::Confirm);
            }
            Action::Enter => self.tell(text::TOO_FAST.into()),
            _ => self.scroll_removal(action),
        }
    }

    pub(super) fn act_on_confirm(&mut self, action: Action) -> Vec<Effect> {
        let Some(removal) = &mut self.removal else {
            self.go_to_stage(Stage::List);
            return Vec::new();
        };
        let is_agreed = match action {
            Action::Yes => true,
            Action::Enter => removal.is_enter_enough(),
            _ => false,
        };
        match action {
            Action::Back | Action::Left => {
                removal.first_row = 0;
                self.go_to_stage(Stage::Review);
            }
            Action::Enter if !is_agreed => {
                let notice = text::say_enter_does_not_count(removal.way_out);
                self.tell(notice);
            }
            Action::Enter | Action::Yes if !self.pace.is_last_press_deliberate() => {
                self.tell(text::TOO_FAST.into());
            }
            _ if is_agreed => {
                removal.start(self.now);
                let approved = removal.approved.clone();
                self.go_to_stage(Stage::Progress);
                return vec![Effect::Apply(approved)];
            }
            _ => self.scroll_removal(action),
        }
        Vec::new()
    }

    pub(super) fn act_during_removal(&mut self, action: Action) -> Vec<Effect> {
        let Some(removal) = &mut self.removal else {
            return Vec::new();
        };
        let asks_to_stop = matches!(action, Action::Interrupt | Action::Back | Action::Quit);
        if asks_to_stop && !removal.is_stopping {
            removal.is_stopping = true;
            return vec![Effect::CancelApply];
        }
        if action == Action::Interrupt {
            return vec![Effect::LeaveAtOnce];
        }
        self.scroll_removal(action);
        Vec::new()
    }

    pub(super) fn act_on_result(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Enter if !self.pace.is_last_press_deliberate() => Vec::new(),
            Action::Enter | Action::Back | Action::ScanAgain => {
                let fills_the_trash = self.fills_the_trash();
                self.leave_removal();
                let mut effects = if self.screen == Screen::Analyze {
                    self.explore()
                } else {
                    self.start_scan()
                };
                if fills_the_trash && !self.is_new(Tool::Clean) {
                    effects.extend(self.start_scan_of(Tool::Clean));
                }
                effects
            }
            _ => {
                self.scroll_removal(action);
                Vec::new()
            }
        }
    }

    pub(super) fn scroll_removal(&mut self, action: Action) {
        let page = view::count_lines_of_a_page(self);
        if let Some((distance, removal)) = action.find_distance(page).zip(self.removal.as_mut()) {
            removal.first_row = removal.first_row.saturating_add_signed(distance);
        }
    }

    pub(super) fn follow_removal(&mut self, event: ApplyEvent) {
        if self.stage == Stage::Progress
            && let Some(removal) = &mut self.removal
        {
            removal.follow(event, self.now);
        }
    }

    pub(super) fn finish_removal(&mut self, result: Result<Report, NotStarted>) {
        if self.stage != Stage::Progress {
            return;
        }
        let Some(removal) = &mut self.removal else {
            return;
        };
        let result = match result {
            Err(NotStarted::WouldNotBeWrittenDown(problem)) if !removal.is_stopping => {
                removal.ask_again_without_journal(problem);
                return self.go_to_stage(Stage::Confirm);
            }
            Err(NotStarted::WouldNotBeWrittenDown(problem)) => Err(Failure::refused(problem)),
            Err(NotStarted::Refused(failure)) => Err(failure),
            Ok(report) => Ok(report),
        };
        removal.finish(result);
        self.overview.forget_total(removal.approved.tool);
        self.tally.note_removal(removal);
        let list = self.lists.of_mut(removal.approved.tool);
        list.forget_removed(removal.iterate_removed_ids());
        let gone: Vec<PathBuf> = removal.iterate_removed_paths().collect();
        let root = self.explorer.root.clone();
        self.explorer.marks.forget_what_went(&root, &gone);
        self.go_to_stage(Stage::Result);
    }

    fn fills_the_trash(&self) -> bool {
        let removal = self.removal.as_ref();
        removal.is_some_and(|removal| {
            let moves_something = matches!(removal.way_out, WayOut::ToTheTrash | WayOut::InTwoWays);
            moves_something && removal.approved.tool != Tool::Clean
        })
    }

    fn leave_removal(&mut self) {
        self.removal = None;
        self.go_to_stage(Stage::List);
    }
}
