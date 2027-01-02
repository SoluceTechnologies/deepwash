use crate::exec::{NotOffered, OwnerOffer, write_with_variables};
use crate::model::{Item, Risk, Size, State, Target, Tool, Weight, WhyNotAvailable, WhyNotTicked};
use crate::providers::COMMAND;
use crate::upkeep::{Finding, Need, UpkeepAction, find_position};

pub const ANSWER: &str = "Answer";
pub const FOUND: &str = "Found";
pub const WHY: &str = "Why";
pub const CHANGES: &str = "What it does";
pub const SHOWS_MORE: &str = "To see more, run";
pub const SOURCE: &str = "Source";
const NEED: &str = "Need";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Usefulness {
    Needed,
    Unknown,
    OnRequest,
    NotNeeded,
}

impl Usefulness {
    const ALL: [Self; 4] = [
        Self::Needed,
        Self::Unknown,
        Self::OnRequest,
        Self::NotNeeded,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Needed => "needed",
            Self::Unknown => "unknown",
            Self::OnRequest => "on_request",
            Self::NotNeeded => "not_needed",
        }
    }
}

const DONE_BY_DEEPWASH: &str = "Deepwash can do this";
const DONE_BY_THE_PERSON: &str = "Only you can decide about this";
const NOTHING_TELLS: &str = "Nothing on this computer tells whether it is needed";
const ONLY_SHOWN: &str = "only shown";
const NOT_NEEDED: &str = "not needed";
const WHY_UNKNOWN: &str = "it is not known whether it is needed";
const WHY_ADMINISTRATOR: &str = "it needs the rights of the administrator";

pub(super) type Offered = Result<OwnerOffer, NotOffered>;

pub(super) fn describe(finding: &Finding, offered: Option<Offered>) -> Option<Item> {
    let (need, answer) = match &finding.need {
        Need::Needed(answer) => (Usefulness::Needed, answer.as_str()),
        Need::NotNeeded(answer) => (Usefulness::NotNeeded, answer.as_str()),
        Need::Unknown(answer) => (Usefulness::Unknown, answer.as_str()),
        Need::OnRequest => (Usefulness::OnRequest, NOTHING_TELLS),
        Need::DoesNotApply(_) => return None,
    };
    let task = finding.task;
    let (changes, shows_more) = match task.action {
        UpkeepAction::Command { changes, .. } => (Some(changes), None),
        UpkeepAction::Report { shows_more } => (None, Some(shows_more)),
    };
    let report = Target::Report {
        shows_more: shows_more.unwrap_or_default().to_string(),
    };
    let needs_administrator = (offered.iter().flatten()).any(|offer| offer.row.needs_administrator);
    let in_short = match task.action {
        UpkeepAction::Command { .. } => NOT_NEEDED,
        UpkeepAction::Report { .. } => ONLY_SHOWN,
    };
    let (target, state) = match offered {
        Some(Ok(offer)) => (
            offer.target,
            describe_state(finding.hindrance.clone().or(offer.why_it_cannot_run)),
        ),
        Some(Err(problem)) => (report, State::Skipped(explain(problem).into())),
        None => (
            report,
            State::Skipped(WhyNotAvailable::new(answer, in_short)),
        ),
    };
    let found = finding.details.join(", ");
    let command = target.find_command_line();
    let command = command.map(|words| write_with_variables(words, &[]));
    let details = [
        (NEED, Some(need.name())),
        (ANSWER, Some(answer)),
        (
            FOUND,
            Some(found.as_str()).filter(|found| !found.is_empty()),
        ),
        (WHY, Some(task.why)),
        (CHANGES, changes),
        (COMMAND, command.as_deref()),
        (SHOWS_MORE, shows_more),
        (SOURCE, Some(task.source)),
    ];
    let details = details.into_iter();
    Some(Item {
        id: task.id.to_string(),
        tool: Tool::Optimize,
        group: shows_more
            .map_or(DONE_BY_DEEPWASH, |_| DONE_BY_THE_PERSON)
            .to_string(),
        label: task.name.to_string(),
        details: details
            .filter_map(|(name, value)| Some((name.to_string(), value?.to_string())))
            .collect(),
        reasons_not_ticked: list_reasons(need, task.why, needs_administrator),
        preselected: need == Usefulness::Needed
            && !needs_administrator
            && state == State::Available,
        target,
        size: Size::Exact(0),
        risk: Risk::Safe,
        state,
        last_used: None,
        blocked_by: Vec::new(),
        stops_first: Vec::new(),
    })
}

fn describe_state(why_it_cannot_run: Option<String>) -> State {
    why_it_cannot_run.map_or(State::Available, |reason| State::Skipped(reason.into()))
}

fn explain(problem: NotOffered) -> String {
    match problem {
        NotOffered::NoProgram => "the program that does it is not installed".into(),
        NotOffered::NothingToDo | NotOffered::NoPlace(_) => {
            "the folder that it is about is not there".into()
        }
        NotOffered::LeftToItsAccount(reason) | NotOffered::Unknown(reason) => reason,
    }
}

fn list_reasons(need: Usefulness, why: &str, needs_administrator: bool) -> Vec<WhyNotTicked> {
    let about_the_need = match need {
        Usefulness::Unknown => Some(WhyNotTicked::new(WHY_UNKNOWN, Weight::Passing)),
        Usefulness::OnRequest => Some(WhyNotTicked::new(start_small(why), Weight::Lasting)),
        Usefulness::Needed | Usefulness::NotNeeded => None,
    };
    let administrator =
        needs_administrator.then(|| WhyNotTicked::new(WHY_ADMINISTRATOR, Weight::Passing));
    about_the_need.into_iter().chain(administrator).collect()
}

fn start_small(sentence: &str) -> String {
    let mut letters = sentence.chars();
    let first = letters.next().map(|letter| letter.to_ascii_lowercase());
    first.into_iter().chain(letters).collect()
}

pub fn find_upkeep_detail<'item>(item: &'item Item, wanted: &str) -> Option<&'item str> {
    if item.tool != Tool::Optimize {
        return None;
    }
    let mut details = item.details.iter();
    let (_, value) = details.find(|(name, _)| name == wanted)?;
    Some(value)
}

pub fn read_need(item: &Item) -> Option<Usefulness> {
    let name = find_upkeep_detail(item, NEED)?;
    let mut known = Usefulness::ALL.into_iter();
    known.find(|need| need.name() == name)
}

pub fn is_upkeep_report(item: &Item) -> bool {
    find_upkeep_detail(item, SHOWS_MORE).is_some()
}

pub fn rank_upkeep(item: &Item) -> (bool, Option<Usefulness>, Option<usize>) {
    (
        is_upkeep_report(item),
        read_need(item),
        find_position(&item.id),
    )
}
