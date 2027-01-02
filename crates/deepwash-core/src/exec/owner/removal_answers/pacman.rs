use super::{ANOTHER_FORM, Answer, Removed};
use crate::applications::{Source, is_package_name};

pub(super) fn read(text: &str) -> Answer {
    text.lines().map(read_line).collect()
}

fn read_line(line: &str) -> Result<Removed, &'static str> {
    match line.split(' ').collect::<Vec<_>>()[..] {
        [name, version] if is_package_name(Source::Pacman, name) && !version.is_empty() => {
            Ok(Removed {
                name: name.to_string(),
                version: version.to_string(),
            })
        }
        _ => Err(ANOTHER_FORM),
    }
}
