use super::{ANOTHER_FORM, Answer, CHANGES_MORE, Removed, TAKES_ORPHANS, check_count};
use crate::applications::{Source, is_package_name};

const TITLES: [&str; 5] = ["Package", "Arch", "Version", "Repository", "Size"];
const REMOVES: [&str; 2] = ["Removing:", "Removing dependent packages:"];
const REMOVES_ORPHANS: &str = "Removing unused dependencies:";
const SUMMARY: &str = "Transaction Summary:";
const COUNT: &str = "Removing:";
const NOTHING: &str = "Nothing to do.";

pub(super) fn read(text: &str) -> Answer {
    let mut lines = text.lines();
    let is_title = |line: &str| line.split_whitespace().eq(TITLES);
    if !lines.any(is_title) {
        let is_nothing = text.lines().any(|line| line.trim() == NOTHING);
        return if is_nothing {
            Ok(Vec::new())
        } else {
            Err(ANOTHER_FORM)
        };
    }
    let mut removed = Vec::new();
    let mut is_below_a_title = false;
    for line in lines.by_ref() {
        match line.trim_end() {
            "" => {}
            SUMMARY => {
                let counts = lines.take_while(|line| !line.trim().is_empty()).collect();
                return read_counts(counts).and_then(|count| {
                    check_count(count, &removed)?;
                    Ok(removed)
                });
            }
            title if REMOVES.contains(&title) => is_below_a_title = true,
            REMOVES_ORPHANS => return Err(TAKES_ORPHANS),
            title if !title.starts_with(' ') => return Err(CHANGES_MORE),
            row if is_below_a_title => removed.push(read_row(row).ok_or(ANOTHER_FORM)?),
            _ => return Err(ANOTHER_FORM),
        }
    }
    Err(ANOTHER_FORM)
}

fn read_row(row: &str) -> Option<Removed> {
    let mut columns = row.split_whitespace();
    let (name, architecture, version) = (columns.next()?, columns.next()?, columns.next()?);
    let name = format!("{name}.{architecture}");
    is_package_name(Source::Dnf, &name).then(|| Removed {
        name,
        version: version.to_string(),
    })
}

fn read_counts(counts: Vec<&str>) -> Result<&str, &'static str> {
    let [count] = counts[..] else {
        return Err(CHANGES_MORE);
    };
    let count = count.trim().strip_prefix(COUNT).ok_or(CHANGES_MORE)?;
    match count.split_whitespace().collect::<Vec<_>>()[..] {
        [count, "package" | "packages"] => Ok(count),
        _ => Err(ANOTHER_FORM),
    }
}
