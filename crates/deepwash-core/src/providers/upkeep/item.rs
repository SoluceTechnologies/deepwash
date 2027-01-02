use crate::exec::{NotOffered, OwnerOffer};
use crate::model::{Item, Risk, Size, State, Target, Tool, Weight, WhyNotTicked};
use crate::upkeep::{Finding, Need, UpkeepAction, find_position};

pub const ANSWER: &str = "Answer";
pub const FOUND: &str = "Found";
pub const WHY: &str = "Why";
pub const CHANGES: &str = "What it does";
pub const SHOWS_MORE: &str = "To see more, run";
pub const SOURCE: &str = "Source";
pub const DELETES: &str = "It would delete";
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
    let (target, state) = match offered {
        Some(Ok(offer)) => (offer.target, describe_state(offer.why_it_cannot_run)),
        Some(Err(problem)) => (report, State::Skipped(explain(problem))),
        None => (report, State::Skipped(answer.to_string())),
    };
    let deletes = write_what_it_deletes(&finding.deletes);
    let found = finding.details.join(", ");
    let details = [
        (NEED, Some(need.name())),
        (ANSWER, Some(answer)),
        (
            FOUND,
            Some(found.as_str()).filter(|found| !found.is_empty()),
        ),
        (WHY, Some(task.why)),
        (CHANGES, changes),
        (DELETES, deletes.as_deref()),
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
        reasons_not_ticked: list_reasons(need, task.why, needs_administrator, deletes.as_deref()),
        preselected: need == Usefulness::Needed
            && !needs_administrator
            && deletes.is_none()
            && state == State::Available,
        target,
        size: Size::Exact(0),
        risk: if deletes.is_some() {
            Risk::Data
        } else {
            Risk::Safe
        },
        state,
        last_used: None,
        blocked_by: Vec::new(),
    })
}

fn describe_state(why_it_cannot_run: Option<String>) -> State {
    why_it_cannot_run.map_or(State::Available, State::Skipped)
}

fn explain(problem: NotOffered) -> String {
    match problem {
        NotOffered::NoProgram => "the program that does it is not installed".into(),
        NotOffered::NothingToDo | NotOffered::NoPlace(_) => {
            "the folder that it is about is not there".into()
        }
        NotOffered::Unknown(reason) => reason,
    }
}

pub(super) fn write_what_it_deletes(names: &[String]) -> Option<String> {
    (!names.is_empty()).then(|| names.join(", "))
}

fn list_reasons(
    need: Usefulness,
    why: &str,
    needs_administrator: bool,
    deletes: Option<&str>,
) -> Vec<WhyNotTicked> {
    let about_the_need = match need {
        Usefulness::Unknown => Some(WhyNotTicked::new(WHY_UNKNOWN, Weight::Passing)),
        Usefulness::OnRequest => Some(WhyNotTicked::new(start_small(why), Weight::Lasting)),
        Usefulness::Needed | Usefulness::NotNeeded => None,
    };
    let deletes = deletes.map(|names| {
        let text =
            format!("its command would delete {names}, because nothing in 'packages' explains it");
        WhyNotTicked::new(text, Weight::OnlyCopy)
    });
    let administrator =
        needs_administrator.then(|| WhyNotTicked::new(WHY_ADMINISTRATOR, Weight::Passing));
    deletes
        .into_iter()
        .chain(about_the_need)
        .chain(administrator)
        .collect()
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
