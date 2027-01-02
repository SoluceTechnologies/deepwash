use deepwash_core::model::{DockerKind, Item, Risk, Tool, Weight, add_sizes};
use deepwash_core::sanitize::clean_text;

use super::{
    EngineSummary, Fates, Findings, Stakes, WHEN_THE_TRASH_FREES, find_kind, is_an_application,
    is_at, is_left_behind,
};
use crate::out::text::{
    Painter, describe_stakes, list_facts, name_engine, removes_one_path, say_own_files,
    say_volumes, say_what_else_changes, say_what_runs,
};
use crate::out::way_out::WayOut;
use crate::out::words::say_count;

const NAMED_KINDS: [(DockerKind, &str); 5] = [
    (DockerKind::Container, "container"),
    (DockerKind::Image, "image"),
    (DockerKind::Network, "network"),
    (DockerKind::Volume, "volume"),
    (DockerKind::BuildCache, "build cache row"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Agreement {
    Given,
    YesOrNo,
    NameOfEngine(EngineSummary),
}

impl Agreement {
    pub fn ask_unless(is_given: bool) -> Self {
        if is_given { Self::Given } else { Self::YesOrNo }
    }

    fn ask(&self) -> String {
        match self {
            Self::Given => String::new(),
            Self::YesOrNo => "[y/N] ".into(),
            Self::NameOfEngine(engine) => format!(
                "To confirm, type the name of the engine, '{}': ",
                engine.write_name()
            ),
        }
    }

    pub fn is_reached_by(&self, answer: &str) -> bool {
        match self {
            Self::Given => true,
            Self::YesOrNo => is_yes(answer),
            Self::NameOfEngine(engine) => engine.is_named(answer),
        }
    }
}

pub fn write_question(
    findings: &Findings,
    agreement: &Agreement,
    journal_problem: Option<&str>,
    painter: Painter,
) -> String {
    let question = describe_question(findings, journal_problem, painter);
    format!("{question} {}", agreement.ask())
}

pub fn describe_question(
    findings: &Findings,
    journal_problem: Option<&str>,
    painter: Painter,
) -> String {
    let fates = Fates::read(findings);
    let mut question = String::new();
    if let Some(problem) = journal_problem {
        question.push_str(&format!(
            "{}\n",
            say_what_is_not_written_down(&fates, problem)
        ));
    }
    question.push_str(&count_from_each_engine(findings, painter));
    question.push_str(&list_commands(findings));
    if let Some(unique) = say_what_may_be_unique(findings) {
        question.push_str(&format!("{unique}\n"));
    }
    question.push_str(&describe_stakes(findings, painter));
    if !fates.to_the_trash.is_empty() {
        question.push_str(&format!("{WHEN_THE_TRASH_FREES}\n"));
    }
    question.push_str(&ask_what_may_happen(&fates, painter));
    question
}

pub fn describe_last_question(
    findings: &Findings,
    journal_problem: Option<&str>,
    painter: Painter,
) -> Vec<String> {
    let fates = Fates::read(findings);
    let stakes = Stakes::read(findings);
    let warnings = [
        journal_problem.map(|problem| say_what_is_not_written_down(&fates, problem)),
        say_what_may_be_unique(findings),
        say_volumes(&stakes),
        say_own_files(&stakes, painter),
    ];
    let question = ask_what_may_happen(&fates, painter);
    warnings.into_iter().flatten().chain([question]).collect()
}

fn say_what_is_not_written_down(fates: &Fates, problem: &str) -> String {
    let what = match fates.choose_way_out() {
        WayOut::ToTheTrash => "What goes to the Trash",
        WayOut::ForGood | WayOut::InTwoWays => "What is removed",
        WayOut::ByTasks => "What is done",
    };
    format!("{what} will not be written down: {problem}.")
}

fn ask_what_may_happen(fates: &Fates, painter: Painter) -> String {
    let describe = |items: &[&Item]| {
        let size = painter.write_size(add_sizes(items));
        format!("{} ({size})", say_count(items.len(), "item"))
    };
    let mut all = fates.for_good.iter().chain(&fates.to_the_trash);
    if all.any(|item| is_an_application(item)) {
        return ask_to_uninstall(fates, painter);
    }
    let for_good = describe(&fates.for_good);
    let to_the_trash = describe(&fates.to_the_trash);
    match fates.choose_way_out() {
        WayOut::ForGood => format!("Permanently remove {for_good}?"),
        WayOut::ToTheTrash => format!("Move {to_the_trash} to the Trash?"),
        WayOut::ByTasks => {
            let count = WayOut::ByTasks.count(fates.for_good.len());
            format!("Do {count} now?")
        }
        WayOut::InTwoWays => {
            format!("Permanently remove {for_good} and move {to_the_trash} to the Trash?")
        }
    }
}

fn ask_to_uninstall(fates: &Fates, painter: Painter) -> String {
    let describe = |items: &[&Item]| {
        let (applications, leftovers): (Vec<&Item>, Vec<&Item>) =
            items.iter().partition(|item| is_an_application(item));
        let counts = [
            (applications.len(), "application"),
            (leftovers.len(), "item left behind"),
        ];
        let counts = counts.into_iter().filter(|(count, _)| *count > 0);
        let counts = counts.map(|(count, name)| match (count, name) {
            (2.., "item left behind") => format!("{count} items left behind"),
            _ => say_count(count, name),
        });
        let counts: Vec<String> = counts.collect();
        let size = painter.write_size(add_sizes(items));
        format!("{} ({size})", counts.join(" and "))
    };
    let for_good = describe(&fates.for_good);
    let to_the_trash = describe(&fates.to_the_trash);
    match (fates.for_good.is_empty(), fates.to_the_trash.is_empty()) {
        (_, true) => format!("Uninstall {for_good} for good?"),
        (true, false) => format!("Move {to_the_trash} to the Trash?"),
        (false, false) => {
            format!("Uninstall {for_good} for good, and move {to_the_trash} to the Trash?")
        }
    }
}

fn list_commands(findings: &Findings) -> String {
    let ticked = findings.iterate_ticked();
    let (applications, others): (Vec<&Item>, Vec<&Item>) =
        ticked.partition(|item| item.tool == Tool::Uninstall);
    let applications = applications.into_iter().flat_map(|item| {
        let facts = list_facts(item).into_iter();
        let facts = facts.map(|fact| Some(format!("  {fact}")));
        let verb = if is_left_behind(item) {
            "Move to the Trash"
        } else {
            "Uninstall"
        };
        [Some(format!("{verb}: {}", item.label))]
            .into_iter()
            .chain(facts)
    });
    let others = others.into_iter();
    let commands = others.filter(|item| is_told_in_the_question(item));
    let lines = commands.flat_map(|item| {
        let starts_a_program = item
            .target
            .find_command_line()
            .is_some_and(|words| !words.is_empty());
        let verb = match starts_a_program {
            true if removes_one_path(item) => "Removes",
            true => "Runs",
            false => "Empties",
        };
        let is_a_task = item.tool == Tool::Optimize;
        let does = (!is_a_task).then(|| format!("{verb}: {}", item.label));
        [does, say_what_runs(item), say_what_else_changes(item)]
    });
    applications
        .chain(lines)
        .flatten()
        .map(|line| format!("{}\n", clean_text(line.as_ref())))
        .collect()
}

fn is_told_in_the_question(item: &Item) -> bool {
    let words = item.target.find_command_line();
    words.is_some_and(|words| !words.is_empty() || !removes_one_path(item))
}

pub fn say_what_may_be_unique(findings: &Findings) -> Option<String> {
    let items = findings.plan.items.iter();
    let unique = items.filter(|item| item.risk == Risk::Data);
    let unique = unique.filter(|item| findings.selection.holds(item));
    let takes_more = |item: &&Item| is_an_application(item) && !may_be_the_only_copy(item);
    let (greedy, unique): (Vec<&Item>, Vec<&Item>) = unique.partition(takes_more);
    let (greedy, unique) = (greedy.len(), unique.len());
    let unique_items = say_count(unique, "item");
    let unique = (unique > 0)
        .then(|| format!("{unique_items} may hold something that exists nowhere else."));
    let applications = say_count(greedy, "application");
    let greedy = (greedy > 0)
        .then(|| format!("{applications} may take more than itself: read what goes with it."));
    let sentences: Vec<String> = greedy.into_iter().chain(unique).collect();
    (!sentences.is_empty()).then(|| sentences.join(" "))
}

pub fn may_be_the_only_copy(item: &Item) -> bool {
    let mut reasons = item.reasons_not_ticked.iter();
    reasons.any(|reason| reason.weight == Weight::OnlyCopy)
}

fn count_from_each_engine(findings: &Findings, painter: Painter) -> String {
    let mut lines = String::new();
    for engine in &findings.engines {
        let ticked = findings.iterate_ticked().filter(|item| is_at(item, engine));
        let kinds: Vec<DockerKind> = ticked.filter_map(find_kind).collect();
        let counts = NAMED_KINDS.iter().filter_map(|(kind, name)| {
            let count = kinds.iter().filter(|found| *found == kind).count();
            (count > 0).then(|| say_count(count, name))
        });
        if !kinds.is_empty() {
            let counts: Vec<String> = counts.collect();
            let name = name_engine(engine, painter);
            lines.push_str(&format!("{name}: {}\n", counts.join(", ")));
        }
    }
    lines
}

pub fn is_yes(answer: &str) -> bool {
    let answer = answer.trim();
    ["y", "yes"]
        .iter()
        .any(|yes| answer.eq_ignore_ascii_case(yes))
}
