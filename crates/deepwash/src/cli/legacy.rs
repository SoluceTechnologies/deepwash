use std::ffi::OsString;

use super::raw::{find_command, has_option, is_option, list_options, list_positional};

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
const OF_DOCKER: [OldOption; 5] = [FULL, IMAGES, VOLUMES, EXECUTE, MIN_SIZE];

pub fn legacy_hint(arguments: &[OsString]) -> Option<String> {
    match find_command(arguments).as_deref() {
        Some("c") => Some(explain_clean(arguments)),
        Some("clean") => is_old_form_of_clean(arguments).then(|| explain_clean(arguments)),
        Some("docker") => {
            let mut given = OF_DOCKER.iter().filter(|old| old.is_in(arguments));
            given.next().map(OldOption::explain)
        }
        _ => {
            let given = OF_CLEAN.iter().filter(|old| old.is_in(arguments));
            let explanations: Vec<String> = given.map(OldOption::explain).collect();
            (!explanations.is_empty()).then(|| explanations.join(". "))
        }
    }
}

fn is_old_form_of_clean(arguments: &[OsString]) -> bool {
    let mut old_options = OF_CLEAN.iter();
    has_a_path(arguments)
        || has_option(arguments, "--name")
        || old_options.any(|old| old.is_in(arguments))
}

fn has_a_path(arguments: &[OsString]) -> bool {
    list_positional(arguments).len() > 1
}

fn explain_clean(arguments: &[OsString]) -> String {
    let has_name = NAME.is_in(arguments) || has_option(arguments, "--name");
    let has_size = MIN_SIZE.is_in(arguments) || has_option(arguments, "--min-size");
    let removes = EXECUTE.is_in(arguments) || has_option(arguments, "--apply");
    let is_about_projects = has_name || has_a_path(arguments);
    let is_about_caches = SYSTEM.is_in(arguments);
    let verb = if removes { "remove" } else { "list" };
    let mut options = String::new();
    if has_size {
        options.push_str(" --min-size SIZE");
    }
    if removes {
        options.push_str(" --apply");
    }
    let mut sentences = vec![String::from(
        "'deepwash clean' now cleans the caches of your applications and developer tools, and takes no path",
    )];
    if is_about_projects || !is_about_caches {
        let name = if has_name { " --name NAME" } else { "" };
        sentences.push(format!(
            "To {verb} the build output of projects, as before: 'deepwash purge PATH{name}{options}'"
        ));
    }
    if is_about_caches || !is_about_projects {
        let novelty = if is_about_caches {
            ""
        } else {
            ", which is something new"
        };
        sentences.push(format!(
            "To {verb} caches{novelty}: 'deepwash clean{options}'"
        ));
    }
    sentences.join(". ")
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
