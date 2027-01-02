mod clipboard;
mod debug_log;
mod exploring;
mod news;
mod panics;
mod reporter;
mod running;
mod screen;
mod signals;
mod tasks;
mod watching;
mod workshop;

use std::io::{self, Write};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::mpsc;
use std::time::{Instant, SystemTime};

use deepwash_core::exec::can_reveal;
use deepwash_core::platform::forget_typed_input;

use debug_log::DebugLog;
use news::{InputGate, read_input};
use panics::record_panics;
use running::{Ending, Running};
use screen::LiveScreen;
use signals::Signals;
use workshop::Workshop;

use super::app::App;
use super::opening::Opening;
use super::text;
use super::theme::ThemeClues;
use crate::commands::{explain_why_nothing_may_go, warn_about_a_root_login};
use crate::exit::{Exit, Failure};
use crate::run::say_what_goes_on;
use crate::session::Session;

pub fn open(opening: Opening, started: Instant) -> Result<Exit, Failure> {
    let session = Session::open()?;
    let theme = ThemeClues::from_env(opening.is_colour_refused);
    let theme = theme.choose_theme(&session.loaded.config);
    let mut app = App::new(opening.start, theme, SystemTime::now());
    app.set_home(&session.dirs.home);
    app.explorer.can_reveal = can_reveal();
    app.explorer.why_nothing_may_go = explain_why_nothing_may_go(&session.dirs);
    app.explorer.warning = warn_about_a_root_login();
    let (sender, news) = mpsc::channel();
    let signals = Signals::listen(&sender).map_err(explain)?;
    let panics = record_panics();
    let mut screen = LiveScreen::enter().map_err(explain)?;
    let mut log = DebugLog::open(opening.writes_details, started);
    let mut workshop = Workshop::new(opening, sender.clone());
    let gate = InputGate::default();
    let outcome = forget_typed_input()
        .and_then(|()| read_input(sender, gate.clone()))
        .and_then(|()| {
            let running = Running {
                app: &mut app,
                screen: &mut screen,
                workshop: &mut workshop,
                news: &news,
                signals: &signals,
                gate: &gate,
                log: &mut log,
            };
            catch_unwind(AssertUnwindSafe(|| running.run()))
                .unwrap_or_else(|panic| Ok(Ending::Panicked(panic)))
        });
    workshop.exploring.cancel();
    drop(screen);
    panics.print();
    log.print();
    for problem in workshop.finish_keeping() {
        let _ = writeln!(io::stderr(), "warning: {problem}");
    }
    let farewells: String = app
        .list_farewells()
        .iter()
        .map(|farewell| format!("{farewell}\n"))
        .collect();
    let _ = io::stdout().write_all(farewells.as_bytes());
    match outcome {
        Ok(Ending::Quit) => Ok(app.conclude()),
        Ok(Ending::Panicked(panic)) => resume_unwind(panic),
        Err(error) if app.has_started_a_removal() => {
            let farewell = format!("{}\n{}", text::LEFT_AT_ONCE, say_what_goes_on());
            let _ = write!(io::stderr(), "error: {error}\n{farewell}");
            Ok(Exit::SomeFailed)
        }
        Err(error) => Err(explain(error)),
    }
}

fn explain(error: io::Error) -> Failure {
    let message = format!(
        "the interface cannot use this terminal: {error}. Add --no-tui to print text instead"
    );
    Failure::new(Exit::SomeFailed, message)
}
