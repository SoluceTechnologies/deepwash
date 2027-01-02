use super::removal_answers::find_short_name;
use super::row::OwnerRow;
use super::still_installed::is_among;
use super::{OwnerError, OwnerTools};
use crate::applications::Source;
use crate::model::CancelToken;

const OF_THIS_COMPUTER: &str = ":native";

impl OwnerTools {
    pub(super) fn list_before(&self, row: &OwnerRow) -> Result<Vec<String>, OwnerError> {
        let Some(source) = find_source_of_packages(row) else {
            return Ok(Vec::new());
        };
        let installed = self.list_installed_packages(source, &CancelToken::new());
        installed.map_err(OwnerError::NotAskedAgain)
    }

    pub(super) fn compare_afterwards(
        &self,
        row: &OwnerRow,
        shown: &[String],
        before: &[String],
        failure: &str,
    ) -> Result<(), OwnerError> {
        let Some(source) = find_source_of_packages(row) else {
            return Ok(());
        };
        let after = self.list_installed_packages(source, &CancelToken::new());
        let after = after.map_err(|cause| OwnerError::NotCompared {
            program: row.program,
            cause: format!("{cause}{failure}"),
        })?;
        let names = find_what_was_not_shown(source, shown, before, &after);
        if names.is_empty() {
            let wanted = shown.first().filter(|_| failure.is_empty());
            let wanted = wanted.map(|wanted| wanted.trim_end_matches(OF_THIS_COMPUTER));
            return match wanted.filter(|wanted| is_among(&after, source, wanted)) {
                Some(_) => Err(OwnerError::StillThere(row.program)),
                None => Ok(()),
            };
        }
        Err(OwnerError::RemovedMore {
            program: row.program,
            way_back: write_way_back(source, &names),
            names,
            failure: failure.to_string(),
        })
    }
}

fn find_source_of_packages(row: &OwnerRow) -> Option<Source> {
    let source = row.command.find_source()?;
    let has_packages = matches!(
        source,
        Source::Apt | Source::Dnf | Source::Zypper | Source::Pacman
    );
    has_packages.then_some(source)
}

pub(super) fn find_what_was_not_shown(
    source: Source,
    shown: &[String],
    before: &[String],
    after: &[String],
) -> Vec<String> {
    let was_shown = |gone: &str| {
        let short_name = (source == Source::Apt)
            .then(|| find_short_name(gone))
            .flatten();
        shown.iter().any(|shown| {
            let shown = shown.strip_suffix(OF_THIS_COMPUTER).unwrap_or(shown);
            shown == gone || Some(shown) == short_name
        })
    };
    let gone = before.iter().filter(|package| !after.contains(package));
    gone.filter(|package| !was_shown(package))
        .cloned()
        .collect()
}

fn write_way_back(source: Source, names: &[String]) -> String {
    let start = match source {
        Source::Dnf => "dnf5 install",
        Source::Zypper => "zypper install",
        Source::Pacman => "pacman --sync",
        _ => "apt-get install",
    };
    format!(
        "To install it again, type: sudo {start} {}",
        names.join(" ")
    )
}
