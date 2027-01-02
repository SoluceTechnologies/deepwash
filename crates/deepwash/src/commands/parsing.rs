use std::ffi::OsString;

use clap::error::ErrorKind;
use clap::{ColorChoice, FromArgMatches};
use deepwash_core::model::DockerKind;
use deepwash_core::sanitize::{clean_text, hide_credentials};

use crate::cli::{Cli, build_command};
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::out::json::Document;

const KINDS: [DockerKind; 5] = [
    DockerKind::Container,
    DockerKind::Image,
    DockerKind::Network,
    DockerKind::Volume,
    DockerKind::BuildCache,
];

pub fn parse(arguments: &[OsString], colours: ColorChoice) -> Result<Cli, clap::Error> {
    let program = [OsString::from("deepwash")];
    build_command()
        .color(colours)
        .try_get_matches_from(program.iter().chain(arguments))
        .and_then(|matches| Cli::from_arg_matches(&matches))
}

pub fn make_error_safe_to_show(
    arguments: &[OsString],
    colours: ColorChoice,
    error: &clap::Error,
) -> Result<clap::Error, Failure> {
    let make_safe = |argument: &OsString| {
        let text = clean_text(argument);
        if is_identifier_of_an_object(&text) {
            text.into()
        } else {
            hide_credentials(&text).into()
        }
    };
    let clean = arguments.iter().map(make_safe);
    let clean: Vec<OsString> = clean.collect();
    parse(&clean, colours).err().ok_or_else(|| {
        let text = error.render().to_string();
        let first_line = text.lines().next().unwrap_or_default();
        let message = hide_credentials(first_line.trim_start_matches("error: "));
        Failure::usage(format!(
            "{message}. Run 'deepwash --help' to see what exists"
        ))
    })
}

fn is_identifier_of_an_object(text: &str) -> bool {
    let Some((object, engine)) = text.split_once('@') else {
        return false;
    };
    let kind = object.split(':').next().unwrap_or_default();
    let is_plain_name = !engine.contains(['@', ':']);
    let is_address = engine.contains("://") && hide_credentials(engine) == engine;
    object.contains(':')
        && KINDS.iter().any(|known| known.name() == kind)
        && (is_plain_name || is_address)
}

pub fn explain_parsing(console: &mut Console, command: Option<&str>, error: &clap::Error) -> Exit {
    let _ = error.print();
    if matches!(
        error.kind(),
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
    ) {
        return Exit::Success;
    }
    if !console.writes_json {
        return Exit::BadUsage;
    }
    let failure = Failure::usage(error.render());
    let document = Document::of_failure(command, true, &failure);
    console.deliver_document(&document, Exit::BadUsage)
}
