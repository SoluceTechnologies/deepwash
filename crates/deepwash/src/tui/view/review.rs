use deepwash_core::model::{Item, Method, Risk, Target, Tool};
use deepwash_core::providers::{CHANGES, DELETES, find_upkeep_detail};
use deepwash_core::sanitize::clean_text;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;

use super::details::list_facts_and_age;
use super::fitting::wrap;
use super::item_row::{ItemRow, shows_an_age};
use super::list::clean_title;
use super::page::{Page, wrap_styled, wrap_with_mark};
use crate::out::text::{Mark, say_what_runs};
use crate::run::Findings;
use crate::tui::app::App;
use crate::tui::removal::{Going, Removal, ReviewRow};
use crate::tui::text;

const INDENT: usize = 6;

pub fn count_lines(app: &App, removal: &Removal, body: Rect) -> (usize, usize) {
    let head = write_head(app, removal, body.width.into()).len();
    (head + removal.review_rows.len(), body.height.into())
}

pub fn draw(app: &App, page: &mut Page, area: Rect) {
    let Some(removal) = &app.removal else {
        return;
    };
    let head = write_head(app, removal, area.width.into());
    let rows = &removal.review_rows;
    page.put_scrolled(area, removal.first_row, head, rows, |row| {
        write_row(app, removal, row, area)
    });
}

fn write_head(app: &App, removal: &Removal, width: usize) -> Vec<Line<'static>> {
    let palette = &app.theme.palette;
    let warnings = removal.warnings.iter();
    let warnings = warnings.flat_map(|line| wrap_with_mark(" ! ", line, width, palette.danger));
    let totals = removal.totals.iter();
    let totals = totals.flat_map(|line| wrap_styled(line, width, Style::new()));
    let blank = Line::raw("");
    let title = Line::styled(format!(" {}", removal.what_happens), palette.title);
    let left = write_what_was_left(app, removal, width);
    left.into_iter()
        .chain(totals)
        .chain(warnings)
        .chain([blank, title])
        .collect()
}

pub fn write_what_was_left(app: &App, removal: &Removal, width: usize) -> Vec<Line<'static>> {
    if removal.left_by_the_scan == 0 {
        return Vec::new();
    }
    let sentence =
        text::say_left_by_the_scan(removal.left_by_the_scan, removal.approved.findings.wording);
    wrap_with_mark(" ! ", &sentence, width, app.theme.palette.danger)
}

pub fn lay_out(app: &App, removal: &Removal, area: Rect) -> Vec<ReviewRow> {
    let findings = &removal.approved.findings;
    let items = &findings.plan.items;
    let width = usize::from(area.width);
    let mut rows = Vec::with_capacity(removal.going.len());
    for going in &removal.going {
        match going {
            Going::Along => rows.push(ReviewRow::Title(text::GOES_ALONG.into())),
            Going::Group(position) => {
                let title = items.get(*position).map_or("", |item| &item.group);
                let title = clean_title(app, findings, title);
                let lines = wrap(&title, width.saturating_sub(2)).into_iter();
                rows.extend(lines.map(ReviewRow::Group));
            }
            Going::Item(position) => {
                rows.push(ReviewRow::Item(*position));
                let item = items.get(*position);
                let trashed = item.filter(|item| {
                    removal.what_happens == text::GOES_IN_TWO_WAYS && goes_to_the_trash(item)
                });
                let trashed = trashed.map(|_| text::THIS_GOES_TO_THE_TRASH.to_string());
                rows.extend(trashed.map(ReviewRow::Fact));
                let facts =
                    item.map(|item| list_what_the_row_leaves_out(app, findings, item, area));
                rows.extend(facts.into_iter().flatten().map(ReviewRow::Fact));
                let reasons = item.map(|item| say_why_it_was_left(item, width));
                rows.extend(reasons.into_iter().flatten().map(ReviewRow::Fact));
            }
        }
    }
    rows
}

fn goes_to_the_trash(item: &Item) -> bool {
    matches!(
        item.target,
        Target::Path {
            method: Method::Trash,
            ..
        }
    )
}

fn say_why_it_was_left(item: &Item, width: usize) -> Vec<String> {
    let mut reasons: Vec<&str> = item.list_reasons_not_ticked().collect();
    let shown = if item.risk == Risk::Data {
        reasons.len()
    } else {
        1
    };
    let left_out = reasons.split_off(shown.min(reasons.len())).len();
    let room = width.saturating_sub(INDENT + 1);
    let sentences = reasons.into_iter().map(|reason| {
        let reason = clean_text(reason.as_ref());
        wrap(&text::say_despite(&reason, left_out), room)
    });
    sentences.flatten().collect()
}

fn list_what_the_row_leaves_out(
    app: &App,
    findings: &Findings,
    item: &Item,
    area: Rect,
) -> Vec<String> {
    let width = usize::from(area.width);
    let room = width.saturating_sub(INDENT + 1);
    if findings.wording.is_about_tasks() {
        let sentences = list_what_a_task_does(item).into_iter();
        return sentences
            .flat_map(|sentence| wrap(&clean_text(sentence.as_ref()), room))
            .collect();
    }
    let label = app.write_label(&item.label);
    let is_label_cut = !describe_row(item, findings).shows_whole_label(app, area, &label);
    let is_command = item.target.find_command_line().is_some();
    let facts = match item.tool {
        Tool::Clean if is_command => list_facts_and_age(app, item, findings),
        Tool::Docker => list_facts_and_age(app, item, findings),
        Tool::Clean | Tool::Purge | Tool::Installer | Tool::Analyze | Tool::Optimize
            if shows_an_age(width) =>
        {
            Vec::new()
        }
        Tool::Clean | Tool::Purge | Tool::Installer | Tool::Analyze | Tool::Optimize => {
            let mut facts = list_facts_and_age(app, item, findings);
            facts.truncate(1);
            facts
        }
    };
    let facts = (!facts.is_empty()).then(|| clean_text(facts.join("; ").as_ref()));
    let label = is_label_cut.then_some(label);
    let sentences = label.into_iter().chain(facts);
    sentences
        .flat_map(|sentence| wrap(&sentence, room))
        .collect()
}

fn list_what_a_task_does(item: &Item) -> Vec<String> {
    let changes = find_upkeep_detail(item, CHANGES).map(str::to_string);
    let deletes = find_upkeep_detail(item, DELETES);
    let deletes = deletes.map(|names| format!("{DELETES}: {names}"));
    let sentences = [changes, deletes, say_what_runs(item)];
    sentences.into_iter().flatten().collect()
}

fn describe_row<'draw>(item: &'draw Item, findings: &'draw Findings) -> ItemRow<'draw> {
    ItemRow {
        item,
        findings,
        mark: Some(Mark::Ticked),
        is_at_cursor: false,
        names_its_group: false,
    }
}

fn write_row(app: &App, removal: &Removal, row: &ReviewRow, area: Rect) -> Line<'static> {
    let findings = &removal.approved.findings;
    let palette = &app.theme.palette;
    match row {
        ReviewRow::Title(title) => Line::styled(format!(" {title}"), palette.title),
        ReviewRow::Group(title) => Line::styled(format!(" {title}"), palette.accent),
        ReviewRow::Fact(fact) => {
            Line::styled(format!("{}{fact}", " ".repeat(INDENT)), palette.faint)
        }
        ReviewRow::Item(position) => findings
            .plan
            .items
            .get(*position)
            .map_or(Line::raw(""), |item| {
                describe_row(item, findings).write(app, area)
            }),
    }
}
