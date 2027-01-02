use std::any::Any;
use std::io::{self, Write};
use std::process;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use deepwash_core::exec::OwnerTools;
use deepwash_core::model::CancelToken;
use deepwash_core::platform::is_terminal_gone;

use super::debug_log::DebugLog;
use super::news::{InputGate, News};
use super::panics::panic_when_a_test_asks;
use super::screen::LiveScreen;
use super::signals::{CODE_AFTER_A_CLOSED_TERMINAL, Signals};
use super::workshop::Workshop;
use crate::exit::Exit;
use crate::run::{
    Findings, ask_for_rights, needs_a_password, say_what_goes_on, say_why_a_password_is_asked,
};
use crate::tui::app::App;
use crate::tui::explorer::ExplorerTask;
use crate::tui::message::{Effect, Message};
use crate::tui::text;

const TIME_BETWEEN_FRAMES: Duration = Duration::from_micros(16_667);
const TIME_BETWEEN_TICKS: Duration = Duration::from_millis(60);

pub enum Ending {
    Quit,
    Panicked(Box<dyn Any + Send>),
}

pub struct Running<'run> {
    pub app: &'run mut App,
    pub screen: &'run mut LiveScreen,
    pub workshop: &'run mut Workshop,
    pub news: &'run Receiver<News>,
    pub signals: &'run Signals,
    pub gate: &'run InputGate,
    pub log: &'run mut DebugLog,
}

impl Running<'_> {
    pub fn run(mut self) -> io::Result<Ending> {
        let started = Instant::now();
        let (width, height) = self.screen.measure()?;
        self.app.update(Message::Resize(width, height));
        let first_effects = self.app.open();
        self.perform(first_effects)?;
        let mut last_drawn: Option<Instant> = None;
        let mut must_draw = false;
        loop {
            must_draw |= self.app.take_need_for_drawing();
            let since_last = last_drawn.map_or(TIME_BETWEEN_FRAMES, |drawn| drawn.elapsed());
            let until_next = TIME_BETWEEN_FRAMES.saturating_sub(since_last);
            if must_draw && (until_next.is_zero() || self.log.has_unanswered_key()) {
                self.screen.draw(self.app)?;
                self.log.note_frame(last_drawn.is_none());
                last_drawn = Some(Instant::now());
                must_draw = false;
                self.app.update(Message::Drawn(started.elapsed()));
                panic_when_a_test_asks("screen");
            }
            let wait = if must_draw {
                until_next
            } else {
                TIME_BETWEEN_TICKS
            };
            let first = self.news.recv_timeout(wait).ok();
            let received = Instant::now();
            for news in first.into_iter().chain(self.news.try_iter()) {
                if let Some(ending) = self.take(news, started)? {
                    return Ok(ending);
                }
                if received.elapsed() >= TIME_BETWEEN_FRAMES {
                    break;
                }
            }
            let code = self.signals.find_code_of_the_end();
            let code = code.or_else(|| is_terminal_gone().then_some(CODE_AFTER_A_CLOSED_TERMINAL));
            if let Some(code) = code {
                self.leave(text::ENDED_FROM_OUTSIDE, code);
            }
            self.app.update(Message::Tick(started.elapsed()));
        }
    }

    fn take(&mut self, news: News, started: Instant) -> io::Result<Option<Ending>> {
        let message = match news {
            News::Message(message) => message,
            News::Key(key, read_at) => {
                self.log.note_key(read_at);
                Message::Key(key, read_at.duration_since(started))
            }
            News::InputLost(error) => return Err(error),
            News::Panicked(panic) => return Ok(Some(Ending::Panicked(panic))),
        };
        self.log.note_msg(&message);
        self.app.update(Message::Tick(started.elapsed()));
        let effects = self.app.update(message);
        self.perform(effects)
    }

    fn perform(&mut self, effects: Vec<Effect>) -> io::Result<Option<Ending>> {
        for effect in effects {
            match effect {
                Effect::StartScan(tool) => self.workshop.start_scan(tool)?,
                Effect::ReadDisk => self.workshop.read_disk()?,
                Effect::ReadHistory => self.workshop.read_history()?,
                Effect::Forget(history) => self.workshop.forget(history)?,
                Effect::StartWatching => self.workshop.watching.start()?,
                Effect::StopWatching => self.workshop.watching.stop(),
                Effect::Explore(task) => self.explore(task)?,
                Effect::Apply(approved) => {
                    let cancel = CancelToken::new();
                    let tools = self.ask_for_rights(&approved.findings, &cancel)?;
                    self.workshop.start_removal(approved, tools, cancel)?;
                }
                Effect::CancelApply => self.workshop.cancel_removal(),
                Effect::Keep(path) => self.workshop.start_keeping(path)?,
                Effect::LeaveAtOnce => {
                    self.leave(text::LEFT_AT_ONCE, Exit::Cancelled.code().into());
                }
                Effect::Quit => return Ok(Some(Ending::Quit)),
            }
        }
        Ok(None)
    }

    fn explore(&mut self, task: ExplorerTask) -> io::Result<()> {
        let exploring = &mut self.workshop.exploring;
        match task {
            ExplorerTask::Walk { walk, marked } => exploring.walk(walk, marked),
            ExplorerTask::Open { request, folder } => exploring.open(request, folder),
            ExplorerTask::AskTheGate { root, mark } => exploring.ask_the_gate(root, mark),
            ExplorerTask::Reveal(path) => exploring.reveal(path),
            ExplorerTask::Copy(path) => self.screen.copy(&path),
        }
    }

    fn ask_for_rights(
        &mut self,
        findings: &Findings,
        cancel: &CancelToken,
    ) -> io::Result<OwnerTools> {
        if !needs_a_password(findings) {
            return Ok(OwnerTools::of_this_computer());
        }
        let count_before = self.signals.count_interrupts();
        let (screen, signals) = (&mut *self.screen, self.signals);
        let must_stop = || signals.find_code_of_the_end().is_some();
        let (tools, opened) = self.gate.let_another_read(|| {
            screen.leave();
            let _ = io::stderr().write_all(say_why_a_password_is_asked(findings).as_bytes());
            let tools = ask_for_rights(cancel, &must_stop);
            let opened = (!must_stop()).then(|| screen.open_again());
            (tools, opened)
        });
        if let Some(code) = signals.find_code_of_the_end() {
            self.leave(text::ENDED_FROM_OUTSIDE, code);
        }
        if self.signals.count_interrupts() != count_before {
            cancel.cancel();
        }
        opened.transpose().map(|_| tools)
    }

    fn leave(&mut self, farewell: &str, code: i32) -> ! {
        self.screen.leave();
        self.log.print();
        let _ = write!(io::stderr(), "{farewell}\n{}", say_what_goes_on());
        process::exit(code);
    }
}
