use std::path::Path;

use deepwash_core::exec::{ApplyEvent, Report};
use deepwash_core::journal::Outcome;
use deepwash_core::metrics::Snapshot;
use deepwash_core::model::{Item, ScanEvent, Size, Target, Tool, Weight, WhyNotTicked};
use deepwash_core::scan::LastTotals;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use super::explorations::{ROOT, build_listing, build_walked, find_walk, list_home, list_largest};
use super::journals::build_history;
use super::objects::{build_engine, list_objects};
use super::person::Person;
use super::plans::{finish, list_folders, tell_opening};
use super::samples::{
    describe_computer_that_tells_little, describe_first_second, describe_full_computer,
    describe_laptop, judge,
};
use crate::commands::Allowed;
use crate::exit::{Exit, Failure};
use crate::tui::explorer::{ExplorerNews, Walked};
use crate::tui::history::ReadHistory;
use crate::tui::message::{Message, NotStarted};
use crate::tui::overview::DiskNews;

const STATES: [fn() -> Snapshot; 4] = [
    describe_laptop,
    describe_first_second,
    describe_computer_that_tells_little,
    describe_full_computer,
];

pub struct RandomNumbers(pub u64);

impl RandomNumbers {
    fn draw_below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005);
        self.0 = self.0.wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % limit
    }

    pub fn choose<Choice: Copy>(&mut self, choices: &[Choice]) -> Choice {
        choices[self.draw_below(choices.len())]
    }
}

fn choose_items(random: &mut RandomNumbers, tool: Tool) -> Vec<Item> {
    let mut items = if tool == Tool::Docker {
        list_objects()
    } else {
        list_folders()
    };
    items.retain(|_| random.draw_below(8) != 0);
    for item in &mut items {
        let change = random.draw_below(20);
        if let Target::Path { identity, .. } = &mut item.target {
            identity.file += u128::from(change == 0);
        }
    }
    items
}

fn choose_key(random: &mut RandomNumbers) -> KeyEvent {
    let code = if random.draw_below(3) == 0 {
        random.choose(&[
            KeyCode::Esc,
            KeyCode::Tab,
            KeyCode::Up,
            KeyCode::Down,
            KeyCode::Left,
            KeyCode::Right,
            KeyCode::PageDown,
            KeyCode::PageUp,
            KeyCode::Home,
            KeyCode::End,
            KeyCode::Backspace,
            KeyCode::F(3),
        ])
    } else if random.draw_below(2) == 0 {
        random.choose(&[KeyCode::Enter, KeyCode::Char('y'), KeyCode::Char(' ')])
    } else {
        let letters: Vec<char> = "anKkjhl/srgmtovcd?123456Éz".chars().collect();
        KeyCode::Char(random.choose(&letters))
    };
    let modifiers = random.choose(&[KeyModifiers::NONE; 9])
        | if random.draw_below(40) == 0 {
            KeyModifiers::CONTROL
        } else {
            KeyModifiers::NONE
        };
    let mut key = KeyEvent::new(code, modifiers);
    key.kind = match random.draw_below(12) {
        0 => KeyEventKind::Repeat,
        1 => KeyEventKind::Release,
        _ => KeyEventKind::Press,
    };
    key
}

fn choose_apply_event(random: &mut RandomNumbers, id: String) -> ApplyEvent {
    if random.draw_below(2) == 0 {
        return ApplyEvent::Started(id);
    }
    let outcome = match random.draw_below(3) {
        0 => Outcome::Removed,
        1 => Outcome::Skipped(
            "a reason that is long enough to need a second line on a small screen, or a third one"
                .into(),
        ),
        _ => Outcome::Failed("no".into()),
    };
    let freed = Size::Exact(5);
    ApplyEvent::Finished { id, outcome, freed }
}

fn choose_explorer_news(random: &mut RandomNumbers, person: &Person) -> ExplorerNews {
    let walk = find_walk(person);
    let chosen = person.app.explorer.marks.list_with_the_awaited();
    if let Some(mark) = chosen.first().filter(|_| random.draw_below(3) != 0) {
        let refused = random.draw_below(3) == 0;
        let holds_a_repository = random.draw_below(2) == 0;
        return ExplorerNews::Judged {
            mark: Box::new(mark.clone()),
            answer: if refused {
                Err("it is kept".into())
            } else {
                Ok(Allowed { holds_a_repository })
            },
        };
    }
    let folder = random.choose(&[ROOT, "/home/zoe/Videos", "/home/zoe/Projects"]);
    match random.draw_below(6) {
        0 => ExplorerNews::Started {
            walk,
            root: ROOT.into(),
        },
        1 => ExplorerNews::Ended {
            walk,
            outcome: Err(Failure::refused("no")),
        },
        2 => ExplorerNews::Ended {
            walk,
            outcome: Ok(Walked {
                largest: list_largest(Path::new(ROOT)),
                ..build_walked()
            }),
        },
        3 => ExplorerNews::Revealed(Err("no".into())),
        _ => {
            let mut entries = list_home(random.choose(&[0, 3, 90]));
            entries.truncate(random.draw_below(8));
            let size = random.choose(&[Size::AtLeast(0), Size::Exact(u64::MAX)]);
            ExplorerNews::Opened {
                request: u64::try_from(random.draw_below(9)).unwrap(),
                listing: build_listing(Path::new(folder), size, entries),
            }
        }
    }
}

pub fn choose_msg(random: &mut RandomNumbers, person: &Person) -> Message {
    let tool = random.choose(Tool::IN_THE_OVERVIEW);
    match random.draw_below(26) {
        25 => Message::Sampled(judge(random.choose(&STATES)())),
        22..=24 => Message::Explorer(choose_explorer_news(random, person)),
        20 => Message::DiskRead(DiskNews {
            free_space: random.choose(&[None, Some(0), Some(118_000_000_000)]),
            total_space: random.choose(&[None, Some(0), Some(u64::MAX)]),
            last_totals: vec![LastTotals {
                tool,
                size: random.choose(&[Size::Exact(0), Size::AtLeast(u64::MAX)]),
                at: tell_opening(),
            }],
        }),
        21 => {
            let mut history = build_history();
            history.runs.truncate(random.draw_below(4));
            let read = Ok(ReadHistory::from(history));
            let problem = Err("the journal cannot be read".into());
            Message::HistoryRead(if random.draw_below(5) == 0 {
                problem
            } else {
                read
            })
        }
        0 => {
            let width = random.choose(&[1, 20, 59, 60, 75, 89, 90, 100, 200]);
            Message::Resize(width, random.choose(&[1, 5, 15, 16, 17, 24, 30, 60]))
        }
        1 => {
            let items = choose_items(random, tool);
            let position = random.draw_below(items.len().max(1));
            let item = items.into_iter().nth(position);
            item.map_or(Message::Paste("x".into()), |item| {
                Message::Scan(tool, ScanEvent::Item(item))
            })
        }
        2 => Message::Scan(
            tool,
            ScanEvent::Sized {
                id: random
                    .choose(
                        &list_folders()
                            .iter()
                            .map(|item| item.id.as_str())
                            .collect::<Vec<_>>(),
                    )
                    .into(),
                size: Size::AtLeast(77),
                last_used: None,
                preselected: true,
                added_reasons: (0..random.draw_below(2))
                    .map(|_| WhyNotTicked::new("unsaved", Weight::OnlyCopy))
                    .collect(),
            },
        ),
        3 if random.draw_below(4) == 0 => {
            Message::ScanDone(tool, Err(Failure::new(Exit::Unavailable, "stopped")))
        }
        3..=5 => {
            let engines = vec![build_engine(random.draw_below(2) == 0)];
            let engines = if tool == Tool::Docker {
                engines
            } else {
                Vec::new()
            };
            let items = choose_items(random, tool);
            Message::ScanDone(tool, Ok(finish(items, engines)))
        }
        6 => {
            let ids = person
                .app
                .find_shown_findings()
                .map_or(Vec::new(), |findings| {
                    findings
                        .plan
                        .items
                        .iter()
                        .map(|item| item.id.clone())
                        .collect()
                });
            let position = random.draw_below(ids.len().max(1));
            let id = ids.into_iter().nth(position).unwrap_or("unknown".into());
            Message::Apply(choose_apply_event(random, id))
        }
        7 => match random.draw_below(4) {
            0 => Message::Applied(Err(NotStarted::WouldNotBeWrittenDown("full".into()))),
            1 => Message::Applied(Err(NotStarted::Refused(Failure::refused("no")))),
            _ => Message::Applied(Ok(Report::default())),
        },
        8 => Message::Mouse(MouseEvent {
            kind: random.choose(&[
                MouseEventKind::Down(MouseButton::Left),
                MouseEventKind::ScrollDown,
                MouseEventKind::ScrollUp,
            ]),
            column: u16::try_from(random.draw_below(210)).unwrap(),
            row: u16::try_from(random.draw_below(62)).unwrap(),
            modifiers: KeyModifiers::NONE,
        }),
        9 => Message::Paste("shop\ny".into()),
        _ => Message::Key(choose_key(random), person.now),
    }
}
