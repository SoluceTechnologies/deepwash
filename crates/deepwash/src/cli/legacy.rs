use std::ffi::OsString;

use super::raw::{find_command, has_option, list_options};

pub fn legacy_hint(arguments: &[OsString]) -> Option<String> {
    match find_command(arguments).as_deref() {
        Some("clean" | "c") => Some(explain_clean(arguments)),
        Some("docker") => Some(explain_docker(arguments)),
        _ if has_option(arguments, &["-e", "--execute"]) => {
            Some("-e and --execute no longer exist. The new form is --apply".into())
        }
        _ if has_short_option(arguments, "n") => {
            Some("-n no longer exists. The new form is --name NAME".into())
        }
        _ => None,
    }
}

fn explain_clean(arguments: &[OsString]) -> String {
    let later = "'deepwash clean' now cleans the whole system, and arrives in a later beta";
    if has_option(arguments, &["-s", "--system"]) {
        return format!("{later}. --system no longer exists: the new form is 'deepwash clean'");
    }
    let mut new_form = String::from("deepwash purge PATH");
    if has_short_option(arguments, "n") || has_long_option(arguments, "--name") {
        new_form.push_str(" --name NAME");
    }
    if has_short_option(arguments, "m") || has_long_option(arguments, "--min-size") {
        new_form.push_str(" --min-size SIZE");
    }
    if has_short_option(arguments, "e") || has_long_option(arguments, "--execute") {
        new_form.push_str(" --apply");
    }
    format!("{later}. For the build output of projects, the new form is '{new_form}'")
}

fn explain_docker(arguments: &[OsString]) -> String {
    let unavailable = "'deepwash docker' is not available in this build";
    if has_short_option(arguments, "f") || has_long_option(arguments, "--full") {
        return format!(
            "{unavailable}. -f and --full no longer exist: the new form will be 'deepwash docker --all --apply'"
        );
    }
    let old_options = ["--images", "--volumes"];
    if has_short_option(arguments, "iv") || has_option(arguments, &old_options) {
        return format!(
            "{unavailable}. -i and -v no longer exist: the new form will be 'deepwash docker --select ID --apply'"
        );
    }
    format!("{unavailable}. It arrives in a later beta")
}

fn has_short_option(arguments: &[OsString], letters: &str) -> bool {
    list_options(arguments).any(|text| {
        let first = text.strip_prefix('-').and_then(|rest| rest.chars().next());
        first.is_some_and(|letter| letters.contains(letter))
    })
}

fn has_long_option(arguments: &[OsString], name: &str) -> bool {
    list_options(arguments).any(|text| {
        let rest = text.strip_prefix(name);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
    })
}
