use std::io::{self, Write};

use deepwash_core::sanitize::clean_text;

use crate::exit::{Exit, Failure};
use crate::out::json::Document;
use crate::out::text::Painter;
use crate::out::wording::Wording;

pub type AnswerReader<'a> = &'a (dyn Fn() -> io::Result<String> + Sync);

pub struct Console<'a> {
    pub results: &'a mut (dyn Write + Send),
    pub messages: &'a mut (dyn Write + Send),
    pub painter: Painter,
    pub message_painter: Painter,
    pub writes_json: bool,
    pub writes_details: bool,
    pub are_results_on_screen: bool,
    pub forget_typed_input: fn() -> io::Result<()>,
    pub read_answer: Option<AnswerReader<'a>>,
}

impl Console<'_> {
    pub fn show(&mut self, text: &str) -> io::Result<()> {
        self.results.write_all(text.as_bytes())?;
        self.results.flush()
    }

    pub fn ask(&mut self, text: &str) -> io::Result<()> {
        self.messages.write_all(text.as_bytes())?;
        self.messages.flush()
    }

    pub fn tell(&mut self, text: &str) {
        let _ = self.ask(text);
    }

    pub fn warn(&mut self, warning: &str) {
        self.tell(&format!("warning: {}\n", clean_lines(warning)));
    }

    pub fn detail(&mut self, detail: &str) {
        if self.writes_details {
            self.tell(&format!("debug: {}\n", clean_lines(detail)));
        }
    }

    pub fn report(&mut self, failure: &Failure, wording: Wording) {
        self.report_problem(failure);
        self.tell(&format!("{}\n", wording.say_that_nothing_happened()));
    }

    pub fn report_problem(&mut self, failure: &Failure) {
        let message = clean_lines(&failure.message);
        self.tell(&format!("error: {message}\n"));
    }

    pub fn deliver(&mut self, text: &str, exit: Exit) -> Exit {
        match self.show(text) {
            Ok(()) => exit,
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => exit,
            Err(error) => {
                self.tell(&format!("error: the output cannot be written: {error}\n"));
                match exit {
                    Exit::Success | Exit::Refused => Exit::SomeFailed,
                    _ => exit,
                }
            }
        }
    }

    pub fn deliver_document(&mut self, document: &Document, exit: Exit) -> Exit {
        match document.render() {
            Ok(text) => self.deliver(&text, exit),
            Err(error) => {
                self.tell(&format!("error: the document cannot be made: {error}\n"));
                Exit::SomeFailed
            }
        }
    }
}

fn clean_lines(text: &str) -> String {
    let lines: Vec<String> = text.lines().map(|line| clean_text(line.as_ref())).collect();
    lines.join("\n")
}
