use std::ffi::OsString;

use super::raw::{find_command, has_option, is_option, list_options};

struct OldOption {
    letter: char,
    long: Option<&'static str>,
    takes_value: bool,
    new_form: &'static str,
}

const EXECUTE: OldOption = OldOption {
    letter: 'e',
    long: Some("--execute"),
    takes_value: false,
    new_form: "--apply",
};
const NAME: OldOption = OldOption {
    letter: 'n',
    long: None,
    takes_value: true,
    new_form: "--name NAME",
};
const MIN_SIZE: OldOption = OldOption {
    letter: 'm',
    long: None,
    takes_value: true,
    new_form: "--min-size SIZE",
};
const SYSTEM: OldOption = OldOption {
    letter: 's',
    long: Some("--system"),
    takes_value: false,
    new_form: "'deepwash clean'",
};
const OF_CLEAN: [OldOption; 4] = [NAME, MIN_SIZE, EXECUTE, SYSTEM];

const FULL: OldOption = OldOption {
    letter: 'f',
    long: Some("--full"),
    takes_value: false,
    new_form: "deepwash docker --all --apply",
};
const IMAGES: OldOption = OldOption {
    letter: 'i',
    long: Some("--images"),
    takes_value: false,
    new_form: "deepwash docker --select ID --apply",
};
const VOLUMES: OldOption = OldOption {
    letter: 'v',
    long: Some("--volumes"),
    ..IMAGES
};
const OF_DOCKER: [OldOption; 3] = [FULL, IMAGES, VOLUMES];

pub fn legacy_hint(arguments: &[OsString]) -> Option<String> {
    match find_command(arguments).as_deref() {
        Some("clean" | "c") => Some(explain_clean(arguments)),
        Some("docker") => Some(explain_docker(arguments)),
        _ => {
            let given = OF_CLEAN.iter().filter(|old| old.is_in(arguments));
            let explanations: Vec<String> = given.map(OldOption::explain).collect();
            (!explanations.is_empty()).then(|| explanations.join(". "))
        }
    }
}

fn explain_clean(arguments: &[OsString]) -> String {
    let later = "'deepwash clean' now cleans the whole system, and arrives in a later beta";
    let removes = EXECUTE.is_in(arguments);
    if SYSTEM.is_in(arguments) {
        let apply = if removes { " --apply" } else { "" };
        return format!(
            "{later}. -s and --system no longer exist: the new form will be 'deepwash clean{apply}'"
        );
    }
    let mut new_form = String::from("deepwash purge PATH");
    if NAME.is_in(arguments) || has_option(arguments, "--name") {
        new_form.push_str(" --name NAME");
    }
    if MIN_SIZE.is_in(arguments) || has_option(arguments, "--min-size") {
        new_form.push_str(" --min-size SIZE");
    }
    if removes {
        new_form.push_str(" --apply");
    }
    format!("{later}. For the build output of projects, the new form is '{new_form}'")
}

fn explain_docker(arguments: &[OsString]) -> String {
    let unavailable = "'deepwash docker' is not available in this build";
    match OF_DOCKER.iter().find(|old| old.is_in(arguments)) {
        None => format!("{unavailable}. It arrives in a later beta"),
        Some(old) => format!(
            "{unavailable}. {} no longer exist: the new form will be '{}'",
            old.name(),
            old.new_form
        ),
    }
}

impl OldOption {
    fn is_in(&self, arguments: &[OsString]) -> bool {
        list_options(arguments).any(|text| {
            let is_long = self.long.is_some_and(|name| is_option(&text, name));
            is_long || holds_letter(&text, self.letter)
        })
    }

    fn name(&self) -> String {
        let short = format!("-{}", self.letter);
        self.long
            .map_or(short.clone(), |long| format!("{short} and {long}"))
    }

    fn explain(&self) -> String {
        let verb = if self.long.is_some() {
            "exist"
        } else {
            "exists"
        };
        format!(
            "{} no longer {verb}: the new form is {}",
            self.name(),
            self.new_form
        )
    }
}

fn holds_letter(text: &str, letter: char) -> bool {
    let Some(letters) = text.strip_prefix('-').filter(|rest| !rest.starts_with('-')) else {
        return false;
    };
    for given in letters.chars() {
        if given == letter {
            return true;
        }
        let mut known = OF_CLEAN.iter();
        if known.any(|old| old.takes_value && old.letter == given) {
            return false;
        }
    }
    false
}
