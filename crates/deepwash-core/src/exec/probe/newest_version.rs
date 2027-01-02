use std::env;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use super::run::{Limits, run_within};
use super::{ProbeError, Program};
use crate::exec::OwnerTools;
use crate::model::CancelToken;
use crate::update::NEWEST_VERSIONS;

const CURL: &str = "curl";
const LONGEST_WAIT_OF_CURL: &str = "10";
const LONGEST_WAIT: Duration = Duration::from_secs(12);
const LARGEST_ANSWER: u64 = 60_000;
const ARGUMENTS: [&str; 11] = [
    "--disable",
    "--proto",
    "=https",
    "--silent",
    "--show-error",
    "--fail",
    "--max-time",
    LONGEST_WAIT_OF_CURL,
    "--user-agent",
    "deepwash",
    NEWEST_VERSIONS,
];
const WAY_TO_THE_NETWORK: [&str; 9] = [
    "ALL_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "all_proxy",
    "https_proxy",
    "no_proxy",
    "CURL_CA_BUNDLE",
    "SSL_CERT_FILE",
    "SystemRoot",
];
const NO_NAME_OF_THE_PROXY: i32 = 5;
const NO_NAME_OF_THE_SERVER: i32 = 6;
const NO_CONNECTION: i32 = 7;
const REFUSED_BY_THE_SERVER: i32 = 22;
const TOO_SLOW: i32 = 28;
const NO_SAFE_CONNECTION: i32 = 35;
const WRONG_CERTIFICATE: i32 = 60;
const PROXY_WANTS_A_NAME: [&str; 2] = ["response 407", "code 407 from proxy"];
const TOO_MANY_QUESTIONS: [&str; 2] = ["403", "429"];

#[derive(Debug, thiserror::Error)]
pub enum NoAnswer {
    #[error("the program curl of the system was not found, and Deepwash has no other way to ask")]
    NoCurl,
    #[error("the question was cancelled")]
    Cancelled,
    #[error("{0}")]
    Failed(String),
}

pub fn ask_for_the_newest_version(
    tools: &OwnerTools,
    cancel: &CancelToken,
) -> Result<Vec<u8>, NoAnswer> {
    let curl = tools.find_program_of_the_system(CURL);
    let command = prepare(curl.ok_or(NoAnswer::NoCurl)?, tools);
    let limits = Limits {
        time: LONGEST_WAIT,
        output_bytes: LARGEST_ANSWER,
        accepts_code: &|_| false,
        answers_with_messages: false,
    };
    run_within(Program::Curl, command, Vec::new(), &limits, cancel).map_err(explain)
}

#[allow(
    clippy::disallowed_methods,
    reason = "starts the curl of the system for the one question of Deepwash to the network, which changes nothing"
)]
fn prepare(curl: PathBuf, tools: &OwnerTools) -> Command {
    let mut command = Command::new(curl);
    command.env_clear().current_dir(tools.root());
    for name in WAY_TO_THE_NETWORK {
        if let Some(value) = env::var_os(name) {
            command.env(name, value);
        }
    }
    command.args(ARGUMENTS);
    command
}

pub(super) fn explain(error: ProbeError) -> NoAnswer {
    let (code, message) = match error {
        ProbeError::Cancelled { .. } => return NoAnswer::Cancelled,
        ProbeError::TooSlow { .. } => (TOO_SLOW, String::new()),
        ProbeError::Failed {
            code: Some(code),
            message,
            ..
        } => (code, message),
        other => return NoAnswer::Failed(other.to_string()),
    };
    let has = |status: &str| message.contains(&format!("error: {status}"));
    let mut words = PROXY_WANTS_A_NAME.into_iter();
    let proxy_wants_a_name = words.any(|words| message.contains(words));
    let cause = match code {
        _ if proxy_wants_a_name => {
            "the proxy of your network asks for a name and a password, which Deepwash does not know"
        }
        NO_NAME_OF_THE_PROXY => {
            "the proxy that your variables name was not found. Check HTTPS_PROXY and ALL_PROXY"
        }
        NO_NAME_OF_THE_SERVER | NO_CONNECTION => {
            "there is no connection to GitHub. Check the network, and whether it needs a proxy, which HTTPS_PROXY names"
        }
        REFUSED_BY_THE_SERVER if TOO_MANY_QUESTIONS.into_iter().any(has) => {
            "GitHub answers only some questions an hour for one address of the network, which others may share. Try again in an hour"
        }
        TOO_SLOW => "GitHub did not answer within 10 s. Try again later",
        WRONG_CERTIFICATE | NO_SAFE_CONNECTION => {
            "no safe connection to GitHub could be made. Check the date and the time of this computer. A proxy that reads what goes through it can be the cause too"
        }
        _ => return NoAnswer::Failed(format!("curl failed with code {code}: {message}")),
    };
    NoAnswer::Failed(cause.into())
}
