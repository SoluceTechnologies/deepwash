use std::ops::Add;

use deepwash_core::model::{Size, Tool};

use super::{NOT_RUNNING, Reclaimable};
use crate::exit::Failure;
use crate::out::words::name_tool;

const NOT_EVERYTHING_MEASURED: &str = "not everything could be measured";
const NOTHING_COULD_BE_FREED: &str = "nothing that could be freed was found";

pub enum Answer<'tool> {
    Awaited,
    Failed(&'tool Failure),
    Found {
        could_be_freed: &'tool Reclaimable,
        ticked: Size,
        why_nothing_may_go: Option<&'static str>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Total {
    pub could_be_freed: Size,
    pub ticked: Size,
    pub is_awaited: bool,
    problems: Vec<String>,
}

impl Total {
    pub fn add_up<'tool>(answers: impl Iterator<Item = (Tool, Answer<'tool>)>) -> Self {
        let mut total = Self {
            could_be_freed: Size::Exact(0),
            ticked: Size::Exact(0),
            is_awaited: false,
            problems: Vec::new(),
        };
        let mut is_complete = true;
        for (tool, answer) in answers {
            let counts = tool != Tool::Installer;
            match answer {
                Answer::Awaited => {
                    is_complete &= !counts;
                    total.is_awaited |= counts;
                }
                Answer::Failed(failure) => {
                    is_complete &= !counts;
                    if counts && failure.in_short != NOT_RUNNING {
                        total.note_problem(say_problem(tool, failure.in_short));
                    }
                }
                Answer::Found {
                    why_nothing_may_go: Some(reason),
                    ..
                } => total.note_problem(reason.into()),
                Answer::Found {
                    could_be_freed,
                    ticked,
                    ..
                } if !could_be_freed.goes_to_the_trash => {
                    if !could_be_freed.size.tells_something() {
                        total.note_problem(say_problem(tool, NOT_EVERYTHING_MEASURED));
                    }
                    total.could_be_freed = total.could_be_freed.add(could_be_freed.size);
                    total.ticked = total.ticked.add(ticked);
                }
                Answer::Found { .. } => {}
            }
        }
        if !is_complete {
            total.could_be_freed = total.could_be_freed.as_lower_bound();
        }
        total
    }

    fn note_problem(&mut self, problem: String) {
        if !self.problems.contains(&problem) {
            self.problems.push(problem);
        }
    }

    pub fn is_zero(&self) -> bool {
        self.could_be_freed.known_bytes() == 0
    }

    pub fn explain_zero(&self) -> String {
        if self.problems.is_empty() {
            NOTHING_COULD_BE_FREED.into()
        } else {
            format!("not known ({})", self.problems.join(", "))
        }
    }
}

fn say_problem(tool: Tool, problem: &str) -> String {
    format!("{}: {problem}", name_tool(tool))
}
