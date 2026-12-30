use std::env::consts::OS;

use deepwash_core::config::Config;
use deepwash_core::model::CancelToken;
use deepwash_core::platform::{is_elevated_by_sudo, is_root_user};
use deepwash_core::providers::docker::plan::DockerOpts;
use deepwash_core::providers::docker::{
    DockerEnv, Endpoint, EndpointError, EndpointRequest, resolve,
};

use super::rights::warn_about_administrator;
use crate::cli::{DockerArgs, Global};
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::run::{
    Agreement, EngineSearch, EngineSummary, Job, NOT_RUNNING, Work, advise_to_start_any,
    run_headless,
};
use crate::session::Session;

pub fn docker(
    arguments: &DockerArgs,
    global: &Global,
    cancel: &CancelToken,
    console: &mut Console,
) -> Result<Exit, Failure> {
    let endpoints = find_engines(arguments)?;
    clean_engines(endpoints, arguments, global, cancel, console)
}

pub fn open_engine_search(arguments: &DockerArgs) -> Result<(Session, EngineSearch), Failure> {
    let endpoints = find_engines(arguments)?;
    let session = open_session()?;
    let options = read_options(arguments, &session.loaded.config);
    Ok((session, EngineSearch { endpoints, options }))
}

fn find_engines(arguments: &DockerArgs) -> Result<Vec<Endpoint>, Failure> {
    let request = EndpointRequest {
        context: arguments.context.clone(),
        host: arguments.host.clone(),
    };
    resolve(&request, &DockerEnv::from_env()).map_err(|error| explain(&error))
}

fn open_session() -> Result<Session, Failure> {
    let mut session = Session::open()?;
    if !is_elevated_by_sudo() {
        let warning = warn_about_administrator(is_root_user());
        session.warnings.extend(warning.map(str::to_string));
    }
    Ok(session)
}

pub fn clean_engines(
    endpoints: Vec<Endpoint>,
    arguments: &DockerArgs,
    global: &Global,
    cancel: &CancelToken,
    console: &mut Console,
) -> Result<Exit, Failure> {
    let can_ask = console.read_answer.is_some();
    let agreement = choose_agreement(&endpoints, arguments, global, can_ask)?;
    let session = open_session()?;
    let options = read_options(arguments, &session.loaded.config);
    let job = Job {
        command: "docker",
        work: Work::Engines(EngineSearch { endpoints, options }),
        agreement,
        cancel,
        choice: &arguments.choice,
        filters: arguments.choice.read_filters(),
        searches_a_given_path: false,
    };
    Ok(run_headless(&job, &session, global, console))
}

fn read_options(arguments: &DockerArgs, config: &Config) -> DockerOpts {
    DockerOpts {
        stopped_days: arguments.stopped_older_than.unwrap_or(config.stopped_days),
        cache_days: arguments.cache_older_than.unwrap_or(config.cache_days),
        all: arguments.all,
    }
}

fn choose_agreement(
    endpoints: &[Endpoint],
    arguments: &DockerArgs,
    global: &Global,
    can_ask: bool,
) -> Result<Agreement, Failure> {
    if !arguments.all {
        return Ok(Agreement::ask_unless(global.yes));
    }
    let [endpoint] = endpoints else {
        return Err(explain_several(endpoints));
    };
    let engine = EngineSummary::from(endpoint);
    let is_confirmed = match &arguments.confirm {
        Some(name) if engine.is_named(name) => true,
        Some(_) => {
            return Err(explain_confirmation(
                &engine,
                "--confirm gives another name",
            ));
        }
        None => false,
    };
    if is_confirmed && (global.yes || !can_ask) {
        return Ok(Agreement::Given);
    }
    if global.may_remove() && !can_ask {
        let problem = "no terminal can ask for the name of the engine";
        return Err(explain_confirmation(&engine, problem));
    }
    Ok(Agreement::NameOfEngine(engine))
}

fn explain_several(endpoints: &[Endpoint]) -> Failure {
    let engines = endpoints.iter().map(|endpoint| {
        let engine = EngineSummary::from(endpoint);
        format!("\n  {}: --host {}", engine.describe(), endpoint.host)
    });
    let engines: String = engines.collect();
    Failure::usage(format!(
        "--all empties one engine, and several were found. Add the option of the one to empty:{engines}"
    ))
}

fn explain_confirmation(engine: &EngineSummary, problem: &str) -> Failure {
    Failure::usage(format!(
        "--all --apply removes everything from the {}, but {problem}. To go on, add --confirm '{}'",
        engine.describe(),
        engine.write_name()
    ))
}

fn explain(error: &EndpointError) -> Failure {
    match error {
        EndpointError::NoneFound => Failure::new(
            Exit::Unavailable,
            format!(
                "{error}. Deepwash never starts an engine: {}",
                advise_to_start_any(OS)
            ),
        )
        .say_in_short(NOT_RUNNING),
        EndpointError::RemoteNotNamed { .. } => {
            Failure::refused(error).say_in_short("on another computer")
        }
        EndpointError::UnknownContext { .. }
        | EndpointError::InvalidAddress { .. }
        | EndpointError::NoCertificateFolder
        | EndpointError::ContextAndHost => Failure::usage(error),
        _ => Failure::refused(error),
    }
}
