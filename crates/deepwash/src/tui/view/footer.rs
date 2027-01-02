use deepwash_core::model::Tool;
use ratatui::text::{Line, Span};

use crate::out::way_out::WayOut;
use crate::tui::app::{App, Focus, OverlayKind};
use crate::tui::list::Phase;
use crate::tui::message::{Screen, Stage};
use crate::tui::text;

type Hint = (&'static str, &'static str);

const HELP: Hint = ("?", "help");
const QUIT: Hint = ("q", "quit");
const SPACE_BETWEEN_HINTS: usize = 2;

pub fn write_footer(app: &App, width: usize, shows_details: bool) -> Line<'static> {
    let (first, always) = list_hints(app, shows_details);
    let measure = |(key, label): &Hint| key.chars().count() + label.len() + 1 + SPACE_BETWEEN_HINTS;
    let mut room =
        (width + SPACE_BETWEEN_HINTS).saturating_sub(1 + always.iter().map(measure).sum::<usize>());
    let mut shown: Vec<Hint> = Vec::new();
    for hint in first {
        let needed = measure(&hint);
        if needed > room {
            break;
        }
        room -= needed;
        shown.push(hint);
    }
    let mut spans = vec![Span::raw(" ")];
    for (key, label) in shown.into_iter().chain(always) {
        spans.push(Span::styled(key, app.theme.palette.title));
        spans.push(Span::raw(format!(
            " {label}{}",
            " ".repeat(SPACE_BETWEEN_HINTS)
        )));
    }
    Line::from(spans)
}

fn list_hints(app: &App, shows_details: bool) -> (Vec<Hint>, Vec<Hint>) {
    let symbols = &app.theme.symbols;
    let scroll = (symbols.up_and_down, "scroll");
    let shows_help = app
        .overlay
        .is_some_and(|overlay| overlay.kind == OverlayKind::Help);
    if app.overlay.is_some() {
        let always = if shows_help {
            vec![QUIT]
        } else {
            vec![HELP, QUIT]
        };
        return (vec![("Esc", "close"), scroll], always);
    }
    match app.stage {
        Stage::List => (list_hints_of_the_list(app, shows_details), vec![HELP, QUIT]),
        Stage::Review => (
            vec![("Enter", "go on"), ("Esc", "back"), scroll],
            vec![HELP, QUIT],
        ),
        Stage::Confirm => {
            let removal = app.removal.as_ref();
            let is_enter_enough = removal.is_some_and(|removal| removal.is_enter_enough());
            let key = if is_enter_enough { "Enter" } else { "y" };
            let way_out = removal.map_or(WayOut::ForGood, |removal| removal.way_out);
            let does = text::name_the_act(way_out);
            (vec![(key, does), ("Esc", "back"), scroll], vec![HELP, QUIT])
        }
        Stage::Progress => {
            let removal = app.removal.as_ref();
            if removal.is_some_and(|removal| removal.is_stopping) {
                (vec![], vec![("Ctrl-C", "leave at once")])
            } else {
                (vec![scroll], vec![("Esc", "stop after the current items")])
            }
        }
        Stage::Result => (
            vec![("Enter", say_where_enter_leads(app)), scroll],
            vec![HELP, QUIT],
        ),
    }
}

fn say_where_enter_leads(app: &App) -> &'static str {
    if app.screen == Screen::Analyze {
        "back to the folders, read again"
    } else {
        "back to the list, scanned again"
    }
}

fn list_hints_of_the_list(app: &App, shows_details: bool) -> Vec<Hint> {
    if app.focus == Focus::Sidebar {
        return vec![
            ("Enter", "open"),
            (app.theme.symbols.up_and_down, "choose"),
            ("Tab", "back"),
        ];
    }
    let up_and_down = app.theme.symbols.up_and_down;
    let Some(list) = app.find_list() else {
        return match (app.screen, app.history.opened) {
            (Screen::Analyze, _) => list_hints_of_the_explorer(app, shows_details),
            (Screen::Status, _) => {
                let back = app.can_go_home().then_some(("Esc", "back"));
                let first = [
                    (app.theme.symbols.right, "details"),
                    (up_and_down, "scroll"),
                ];
                first.into_iter().chain(back).collect()
            }
            (Screen::History, Some(_)) => vec![("Esc", "back"), (up_and_down, "scroll")],
            (Screen::History, None) => vec![
                ("Enter", "open"),
                (up_and_down, "choose"),
                ("r", "read again"),
            ],
            _ => vec![
                ("Enter", "open"),
                (up_and_down, "choose"),
                ("r", "scan again"),
            ],
        };
    };
    if list.view.is_typing_filter {
        return vec![("Enter", "keep the filter"), ("Esc", "clear it")];
    }
    match list.phase {
        Phase::Ready => {}
        Phase::Scanning { .. } => return vec![(app.theme.symbols.up_and_down, "move")],
        Phase::NotStarted | Phase::Failed(_) => return vec![("r", "scan again")],
    }
    if list.findings.plan.items.is_empty() {
        return vec![("r", "scan again")];
    }
    let details = (app.theme.symbols.right, "details");
    let all_or_none = match list.tool {
        Tool::Uninstall => ("n", "none"),
        _ => ("a/n", "all/none"),
    };
    let find_and_sort = [("/", "filter"), ("s", "sort"), all_or_none];
    let mut hints = vec![("Space", "select"), ("Enter", "review")];
    if WayOut::of(list.tool).is_about_tasks() {
        hints.extend([details, ("a/n", "all/none"), ("/", "filter")]);
        hints.push(("r", "check again"));
        return hints;
    }
    if shows_details {
        hints.extend(find_and_sort);
        hints.push(details);
    } else {
        hints.push(details);
        hints.extend(find_and_sort);
    }
    hints.extend([("K", "keep"), ("r", "scan again")]);
    hints
}

fn list_hints_of_the_explorer(app: &App, shows_details: bool) -> Vec<Hint> {
    let explorer = &app.explorer;
    if explorer.page().is_typing_filter {
        return vec![("Enter", "keep the filter"), ("Esc", "clear it")];
    }
    if !explorer.has_a_folder() {
        return vec![("r", "read again")];
    }
    let has_a_way_back = !explorer.is_at_the_root() || app.can_go_home();
    let back = has_a_way_back.then_some(("Esc", "back"));
    let more = ("m", "more");
    let mut hints = vec![("Enter", "open")];
    let may_select = !explorer.is_walking() && explorer.why_nothing_may_go.is_none();
    hints.extend(may_select.then_some(("Space", "select")));
    let has_marks = may_select && explorer.marks.count() > 0;
    hints.extend(has_marks.then_some(("d", "trash")));
    hints.extend((!shows_details).then_some(more));
    hints.extend(back);
    hints.extend([
        ("/", "filter"),
        ("t", "largest"),
        ("o", "old"),
        ("s", "sort"),
        ("c", "copy path"),
    ]);
    if explorer.can_reveal {
        hints.push(("v", "file manager"));
    }
    hints.push(("r", "read again"));
    hints
}
