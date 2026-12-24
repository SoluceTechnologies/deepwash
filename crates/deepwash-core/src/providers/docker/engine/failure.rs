use std::error::Error;
use std::io;

use bollard::errors::Error as ClientError;

use crate::exec::EngineError;

const NOT_FOUND: u16 = 404;
const CONFLICT: u16 = 409;
const FIRST_FAILURE_OF_THE_ENGINE: u16 = 500;

pub fn is_not_found(error: &ClientError) -> bool {
    matches!(
        error,
        ClientError::DockerResponseServerError {
            status_code: NOT_FOUND,
            ..
        }
    )
}

pub fn explain_change(error: &ClientError, host: &str) -> EngineError {
    let cause = explain(error, host);
    if was_never_sent(error) {
        return cause;
    }
    let (
        ClientError::DockerResponseServerError { status_code, .. },
        EngineError::Refused { message },
    ) = (error, &cause)
    else {
        return EngineError::OutcomeUnknown {
            cause: Box::new(cause),
        };
    };
    let message = message.clone();
    match *status_code {
        NOT_FOUND => EngineError::NotFound,
        CONFLICT => EngineError::Busy { message },
        FIRST_FAILURE_OF_THE_ENGINE.. => EngineError::FailedMeanwhile { message },
        _ => cause,
    }
}

pub fn explain(error: &ClientError, host: &str) -> EngineError {
    let host = host.to_string();
    let message = describe_causes(error);
    match error {
        _ if was_cut(error) => EngineError::ConnectionLost { message },
        ClientError::DockerResponseServerError {
            status_code,
            message,
        } if message.is_empty() => EngineError::Refused {
            message: format!("code {status_code}, without a reason"),
        },
        ClientError::DockerResponseServerError { message, .. } => EngineError::Refused {
            message: message.clone(),
        },
        ClientError::JsonDataError { .. }
        | ClientError::JsonSerdeError { .. }
        | ClientError::APIVersionParseError {}
        | ClientError::HyperResponseError { .. } => EngineError::UnexpectedAnswer { message },
        ClientError::CertPathError { .. }
        | ClientError::CertParseError { .. }
        | ClientError::CertMultipleKeys { .. } => EngineError::Unsupported {
            host,
            reason: "the files ca.pem, cert.pem and key.pem of this engine are missing or damaged",
        },
        ClientError::SocketNotFoundError(_) => EngineError::NotRunning { host },
        _ => match find_system_error(error) {
            Some(io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused) => {
                EngineError::NotRunning { host }
            }
            Some(io::ErrorKind::PermissionDenied) => EngineError::PermissionDenied { host },
            None if was_connected(error) => EngineError::UnexpectedAnswer { message },
            _ => EngineError::Unreachable { message },
        },
    }
}

fn list_causes<'a>(
    error: &'a (dyn Error + 'static),
) -> impl Iterator<Item = &'a (dyn Error + 'static)> {
    std::iter::successors(Some(error), |error: &&'a (dyn Error + 'static)| {
        (*error).source()
    })
}

fn was_never_sent(error: &ClientError) -> bool {
    match error {
        ClientError::HyperLegacyError { err } => err.is_connect(),
        ClientError::SocketNotFoundError(_) | ClientError::InvalidRequestPathError { .. } => true,
        _ => false,
    }
}

fn was_connected(error: &ClientError) -> bool {
    matches!(error, ClientError::HyperLegacyError { err } if !err.is_connect())
}

fn was_cut(error: &ClientError) -> bool {
    let has_no_end = find_cause_of(error, |err| ClientError::HyperResponseError { err })
        .is_some_and(|cause| cause.is_incomplete_message());
    let has_broken_off = matches!(
        find_system_error(error),
        Some(
            io::ErrorKind::UnexpectedEof
                | io::ErrorKind::BrokenPipe
                | io::ErrorKind::ConnectionReset
                | io::ErrorKind::ConnectionAborted
        )
    );
    !was_never_sent(error) && (has_no_end || has_broken_off)
}

fn find_cause_of<Cause: Error + 'static>(
    error: &ClientError,
    _made_from_the_cause: fn(Cause) -> ClientError,
) -> Option<&Cause> {
    list_causes(error).find_map(|cause| cause.downcast_ref())
}

fn find_system_error(error: &ClientError) -> Option<io::ErrorKind> {
    if let ClientError::IOError { err } = error {
        return Some(err.kind());
    }
    let found = list_causes(error).filter_map(|cause| cause.downcast_ref::<io::Error>());
    found.last().map(io::Error::kind)
}

fn describe_causes(error: &ClientError) -> String {
    let mut causes: Vec<String> = Vec::new();
    for cause in list_causes(error).map(ToString::to_string) {
        if !causes.iter().any(|known| known.contains(&cause)) {
            causes.push(cause);
        }
    }
    causes.join(": ")
}
