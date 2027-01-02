use std::path::Path;

use deepwash_core::model::Size;
use deepwash_core::providers::analyze::Marked;
use deepwash_core::sanitize::clean_text;
use deepwash_core::scan::{EntryKind, FolderEntry, FolderState};
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};

use super::banners::Filter;
use super::fitting::{cut_middle, measure};
use super::item_row::shows_an_age;
use super::line_writer::LineWriter;
use super::meter::draw_meter;
use super::page::{Page, wrap_styled, wrap_with_mark};
use crate::out::text::{Mark, name_entry, say_state};
use crate::out::words::{find_share, say_age, say_share, write_count};
use crate::tui::app::{App, Focus};
use crate::tui::explorer::{Answer, Place, Walk};
use crate::tui::message::Screen;
use crate::tui::text;

const WIDTH_OF_A_SIZE: usize = 9;
const WIDTH_OF_A_SHARE: usize = 5;
const WIDTH_OF_A_SHORT_BAR: usize = 8;
const WIDTH_OF_A_BAR: usize = 12;
const WIDTH_OF_A_LONG_BAR: usize = 20;
const LEAST_WIDTH_WITH_A_LONG_BAR: usize = 100;

pub fn draw(app: &App, page: &mut Page, area: Rect) {
    let explorer = &app.explorer;
    let palette = &app.theme.palette;
    let width = usize::from(area.width);
    if let Walk::Failed(failure) = &explorer.walk {
        let message = clean_text(failure.message.as_ref());
        return page.put_all(area, wrap_with_mark(" ! ", &message, width, palette.danger));
    }
    if !explorer.has_a_folder() {
        let spinner = app.choose_frame_of_spinner();
        let reading = format!("{spinner} {}", text::READING_THE_FOLDERS);
        return page.put_all(area, wrap_styled(&reading, width, palette.accent));
    }
    let shown = explorer.page();
    if shown.rows.is_empty() {
        let message = if !shown.listing.entries.is_empty() {
            text::NOTHING_MATCHES
        } else if explorer.place == Place::Largest {
            text::NO_LARGE_FILE
        } else if explorer.place == Place::Oldest {
            text::NO_OLD_FILE
        } else if shown.listing.problem.is_some() {
            return;
        } else {
            text::EMPTY_FOLDER
        };
        return page.put_all(area, wrap_styled(message, width, palette.accent));
    }
    let rows = shown.rows.iter().enumerate().skip(shown.first_row);
    let lines = rows.take(area.height.into()).filter_map(|(row, position)| {
        let entry = shown.listing.entries.get(*position)?;
        Some(write_entry(app, entry, row == shown.cursor, width))
    });
    page.put_all(area, lines.collect::<Vec<_>>());
}

fn write_entry(app: &App, entry: &FolderEntry, is_at_cursor: bool, width: usize) -> Line<'static> {
    let (palette, symbols) = (&app.theme.palette, &app.theme.symbols);
    let listing = &app.explorer.page().listing;
    let mut line = LineWriter::new(width);
    let pointer = if is_at_cursor { symbols.pointer } else { " " };
    line.push(Span::styled(pointer, palette.title));
    let path = listing.locate(entry);
    line.push(write_box(app, &path, entry));
    line.push(Span::raw(" "));
    let share_of_the_bar = find_share(entry.size, listing.largest);
    let bar = draw_meter(
        share_of_the_bar,
        choose_width_of_the_bar(app.explorer.place, width),
        palette.accent,
        &app.theme,
    );
    bar.into_iter().for_each(|part| line.push(part));
    let share = say_share(entry.size, listing.size);
    line.push(Span::raw(format!(" {share:>WIDTH_OF_A_SHARE$}")));
    let size = if entry.size.tells_something() {
        symbols.write_short_size(entry.size)
    } else {
        String::new()
    };
    line.push(Span::styled(
        format!(" {size:>WIDTH_OF_A_SIZE$}  "),
        palette.size,
    ));
    let end = write_end(app, &path, entry, width);
    let room = line.room.saturating_sub(measure(&end.content) + 3);
    let name = cut_middle(&name_entry(entry), room, symbols);
    line.push(if entry.kind.is_folder() {
        Span::styled(name, palette.accent)
    } else {
        Span::raw(name)
    });
    let gap = line.room.saturating_sub(measure(&end.content) + 1);
    line.push(Span::raw(" ".repeat(gap)));
    line.push(end);
    line.push(Span::raw(" "));
    let mut spans = line.spans;
    if is_at_cursor && app.focus == Focus::Panel {
        for span in &mut spans {
            span.style = span.style.patch(palette.cursor);
        }
    }
    Line::from(spans)
}

fn write_box(app: &App, path: &Path, entry: &FolderEntry) -> Span<'static> {
    let (explorer, palette) = (&app.explorer, &app.theme.palette);
    match explorer.marks.find_answer(path, entry) {
        Some(Answer::MayGo) => Span::styled(Mark::Ticked.write(), palette.success),
        Some(Answer::Awaited) => Span::styled(text::BEING_CHECKED, palette.accent),
        _ if explorer.marks.find_around(path).is_some() => {
            Span::styled(text::INSIDE_A_MARK, palette.success)
        }
        _ if explorer.is_walking() || explorer.why_nothing_may_go.is_some() => Span::raw("   "),
        None if Marked::describe(path, entry).is_ok() => Span::raw(Mark::NotTicked.write()),
        Some(Answer::Refused(_)) | None => Span::styled(Mark::NotAvailable.write(), palette.faint),
    }
}

fn choose_width_of_the_bar(place: Place, width: usize) -> usize {
    if width >= LEAST_WIDTH_WITH_A_LONG_BAR {
        WIDTH_OF_A_LONG_BAR
    } else if shows_an_age(width) && place == Place::Folder {
        WIDTH_OF_A_BAR
    } else {
        WIDTH_OF_A_SHORT_BAR
    }
}

fn write_end(app: &App, path: &Path, entry: &FolderEntry, width: usize) -> Span<'static> {
    let palette = &app.theme.palette;
    let is_being_read = app.explorer.is_walking() && entry.kind == EntryKind::FolderNotWalked;
    if let Some(state) = say_state(entry).filter(|_| !is_being_read) {
        let is_a_gap = entry.kind == EntryKind::Folder(FolderState::Unreadable);
        let style = if is_a_gap {
            palette.danger
        } else {
            palette.faint
        };
        return Span::styled(state, style);
    }
    let offer = app
        .find_offer(path)
        .and_then(|offer| Screen::of(offer.tool));
    let offer = offer.map(|screen| format!("{} {}", text::IN_THE_LIST_OF, screen.name()));
    let shows_age = shows_an_age(width) && entry.newest.is_some();
    let age = shows_age.then(|| say_age(entry.newest, app.tell_time()));
    let parts: Vec<String> = offer.into_iter().chain(age).collect();
    Span::styled(parts.join("  "), palette.faint)
}

pub fn list_banners(app: &App, width: usize) -> Vec<Line<'static>> {
    let explorer = &app.explorer;
    let palette = &app.theme.palette;
    let only_looks = explorer.why_nothing_may_go.as_deref().map(|reason| {
        let sentence = text::say_nothing_may_go(&clean_text(reason.as_ref()));
        wrap_styled(&sentence, width, palette.accent)
    });
    if !explorer.has_a_folder() {
        return only_looks.unwrap_or_default();
    }
    let page = explorer.page();
    let mut lines = match explorer.place {
        Place::Folder => vec![write_total(app)],
        _ if page.listing.entries.is_empty() => Vec::new(),
        place => {
            let files = text::say_which_files(place, page.listing.entries.len());
            wrap_styled(&files, width, palette.accent)
        }
    };
    lines.extend(only_looks.into_iter().flatten());
    if let Some(warning) = explorer.warning {
        lines.extend(wrap_with_mark(" ! ", warning, width, palette.accent));
    }
    let around = explorer.find_mark_around_the_folder();
    if let Some(folder) = around.filter(|_| explorer.place == Place::Folder) {
        let folder = app.shorten_home(&clean_text(folder.as_os_str()));
        let sentence = text::say_folder_is_marked(&folder);
        lines.extend(wrap_styled(&sentence, width, palette.success));
    }
    if let Some(problem) = &page.listing.problem {
        let problem = text::say_not_listed(&clean_text(problem.as_ref()));
        lines.extend(wrap_with_mark(" ! ", &problem, width, palette.danger));
    }
    if !page.filter.is_empty() || page.is_typing_filter {
        let filter = Filter {
            text: &page.filter,
            is_typing: page.is_typing_filter,
            shown: page.rows.len(),
            all: page.listing.entries.len(),
            ticked_and_hidden: explorer.count_marks_out_of_sight(),
        };
        lines.push(filter.write(app, width));
    }
    lines
}

fn write_total(app: &App) -> Line<'static> {
    let (explorer, palette) = (&app.explorer, &app.theme.palette);
    let listing = &explorer.page().listing;
    let size = match listing.size {
        Size::AtLeast(0) => text::WORKING.into(),
        size => app.theme.symbols.write_size(size),
    };
    let files = write_count(listing.files, "file");
    let mut spans = vec![
        Span::styled(format!(" {size}"), palette.size),
        Span::raw(format!(" in {files}")),
    ];
    let state = if explorer.is_walking() {
        let state = if explorer.knows_the_largest {
            text::READING_AGAIN
        } else {
            text::STILL_READING
        };
        Some((
            format!("{} {state}", app.choose_frame_of_spinner()),
            palette.accent,
        ))
    } else if matches!(listing.size, Size::AtLeast(_)) {
        Some((text::A_PART_IS_MISSING.into(), palette.danger))
    } else {
        None
    };
    if let Some((state, style)) = state {
        spans.push(Span::raw("   "));
        spans.push(Span::styled(state, style));
    }
    Line::from(spans)
}
