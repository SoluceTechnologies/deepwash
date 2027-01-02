use std::path::Path;

use deepwash_core::sanitize::clean_text;
use deepwash_core::scan::{EntryKind, FolderEntry};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;

use super::fitting::cut_middle;
use super::page::{Page, wrap_styled};
use crate::out::text::name_entry;
use crate::out::words::{say_age, write_count};
use crate::tui::app::App;
use crate::tui::explorer::Answer;
use crate::tui::message::Screen;
use crate::tui::text;

pub fn draw(app: &App, page: &mut Page, area: Rect) {
    let Some((path, entry)) = app.explorer.find_at_cursor() else {
        return;
    };
    page.put_titled_rule(area, 0, &name_entry(entry));
    let inside = Rect {
        y: area.y + 1,
        height: area.height - 1,
        ..area
    };
    let width = usize::from(area.width);
    let path = clean_text(path.as_os_str());
    let path = cut_middle(&path, width.saturating_sub(2), &app.theme.symbols);
    let path = Line::styled(format!(" {path}"), app.theme.palette.faint);
    let write = |sentences: Vec<String>, between: &str, style: Style| {
        if sentences.is_empty() {
            return Vec::new();
        }
        wrap_styled(&sentences.join(between), width, style)
    };
    let facts = write(list_facts(app, entry), "; ", Style::new());
    let accent = app.theme.palette.accent;
    let mut lines = write(list_reasons(app, entry), " ", accent);
    let room = usize::from(inside.height).saturating_sub(facts.len() + 1);
    lines.truncate(room);
    page.put_all(inside, lines.into_iter().chain(facts).chain([path]));
}

pub fn describe_entry_at_cursor(app: &App, width: usize) -> Vec<Line<'static>> {
    let Some((path, entry)) = app.explorer.find_at_cursor() else {
        return Vec::new();
    };
    let faint = app.theme.palette.faint;
    let path = (clean_text(path.as_os_str()), faint);
    let reasons = list_reasons(app, entry).into_iter();
    let reasons = reasons.map(|reason| (reason, app.theme.palette.accent));
    let facts = list_facts(app, entry).into_iter();
    let facts = facts.map(|fact| (fact, Style::new()));
    let sentences = reasons.chain(facts).chain([path]);
    sentences
        .flat_map(|(sentence, style)| wrap_styled(&sentence, width, style))
        .collect()
}

fn list_reasons(app: &App, entry: &FolderEntry) -> Vec<String> {
    let explorer = &app.explorer;
    let path = explorer.page().listing.locate(entry);
    let around = explorer.marks.find_around(&path);
    let around = around.map(|folder| {
        let folder = app.shorten_home(&clean_text(folder.as_os_str()));
        text::say_inside_a_mark(&folder)
    });
    let answer = match explorer.marks.find_answer(&path, entry) {
        Some(Answer::Awaited) => Some(text::IS_BEING_CHECKED.into()),
        Some(Answer::Refused(reason)) => Some(clean_text(reason.as_ref())),
        Some(Answer::MayGo) | None => None,
    };
    let state = text::explain_entry(&path, entry, explorer.is_walking());
    let reasons = answer.into_iter().chain(state);
    reasons
        .chain(around)
        .chain(name_offer(app, &path))
        .collect()
}

fn name_offer(app: &App, path: &Path) -> Option<String> {
    let offer = app.find_offer(path)?;
    let screen = Screen::of(offer.tool)?;
    let folder = app.shorten_home(&clean_text(offer.folder.as_os_str()));
    let folder = (offer.folder != path).then_some(folder.as_str());
    Some(text::say_who_offers_it(
        screen.name(),
        folder,
        screen.find_number()?,
    ))
}

fn list_facts(app: &App, entry: &FolderEntry) -> Vec<String> {
    let mut facts = Vec::new();
    if entry.size.tells_something() {
        facts.push(app.theme.symbols.write_size(entry.size));
    }
    if matches!(entry.kind, EntryKind::Folder(_)) && entry.size.tells_something() {
        facts.push(write_count(entry.files, "file"));
    }
    if entry.newest.is_some() {
        let age = say_age(entry.newest, app.tell_time());
        facts.push(format!("{}: {age}", text::LAST_CHANGE));
    }
    facts
}
