use std::ffi::OsStr;
use std::future::Future;
use std::time::Duration;

use bollard::errors::Error as ClientError;
use bollard::{ClientVersion, Docker};

use super::client::open_client;
use super::failure::{explain, explain_change};
use super::identifier::read_identity;
use super::runtime::OwnRuntime;
use super::{Change, TimeLimits};
use crate::exec::{EngineError, ProbeError, Program, probe};
use crate::model::CancelToken;
use crate::providers::docker::{Endpoint, EngineKind, podman};

const OLDEST_SUPPORTED: ClientVersion = ClientVersion {
    major_version: 1,
    minor_version: 42,
};

const TOO_OLD: &str = "this engine is older than Docker 23, the oldest version that Deepwash supports, so nothing is removed from it. Update it";
const NOT_IDENTIFIED: &str = "this engine does not say which one it is, so nothing is removed from it: another one could take its place unseen";
const TRY_AGAIN: &str = "Check that it runs well, then try again";

type AskProgram = fn(&[&OsStr], Duration, &CancelToken) -> Result<Vec<u8>, ProbeError>;

pub struct Engine {
    pub(in crate::providers::docker) client: Docker,
    pub(in crate::providers::docker) endpoint: Endpoint,
    pub(in crate::providers::docker) limits: TimeLimits,
    pub(in crate::providers::docker) hides_manifest_lists: bool,
    pub(in crate::providers::docker) ask_program: AskProgram,
    pub(in crate::providers::docker) identity: Option<String>,
    identity_failure: Option<EngineError>,
    runtime: OwnRuntime,
}

impl Engine {
    pub fn connect(endpoint: &Endpoint, cancel: &CancelToken) -> Result<Self, EngineError> {
        let limits = TimeLimits::choose_for(&endpoint.access.address);
        Self::connect_within(endpoint, limits, cancel)
    }

    pub(in crate::providers::docker) fn connect_within(
        endpoint: &Endpoint,
        limits: TimeLimits,
        cancel: &CancelToken,
    ) -> Result<Self, EngineError> {
        let endpoint = &endpoint.follow_links();
        let host = endpoint.host.as_str();
        let runtime = OwnRuntime::start().map_err(|error| EngineError::Unreachable {
            message: error.to_string(),
        })?;
        let client = open_client(endpoint)?;
        let opening = async {
            let client = client.negotiate_version().await?;
            let version = client.version().await?;
            Ok((client, version))
        };
        let (client, version) = runtime.wait_for(limits.opening, cancel, async {
            opening.await.map_err(|error| explain(&error, host))
        })?;
        let kind = podman::read_kind(&version);
        let question = async { client.info().await.map_err(|error| explain(&error, host)) };
        let (identity, identity_failure) = match runtime.wait_for(limits.opening, cancel, question)
        {
            Err(EngineError::Cancelled) => return Err(EngineError::Cancelled),
            Err(error) => (None, Some(error)),
            Ok(info) => (read_identity(kind, &info), None),
        };
        let endpoint = Endpoint {
            kind,
            ..endpoint.clone()
        };
        Ok(Self {
            client,
            endpoint,
            limits,
            hides_manifest_lists: podman::hides_manifest_lists(&version),
            ask_program: ask_docker_program,
            identity,
            identity_failure,
            runtime,
        })
    }

    pub fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }

    pub fn is_older_than_supported(&self) -> bool {
        self.endpoint.kind == EngineKind::Docker && !self.speaks_at_least(&OLDEST_SUPPORTED)
    }

    pub fn find_objection(&self) -> Option<String> {
        if self.is_older_than_supported() {
            return Some(TOO_OLD.into());
        }
        match (&self.identity, &self.identity_failure) {
            (Some(_), _) => None,
            (None, None) => Some(format!("{NOT_IDENTIFIED}. {TRY_AGAIN}")),
            (None, Some(cause)) => Some(format!("{NOT_IDENTIFIED}. The question failed: {cause}")),
        }
    }

    pub(in crate::providers::docker) fn speaks_at_least(&self, version: &ClientVersion) -> bool {
        self.client.client_version() >= *version
    }

    pub(in crate::providers::docker) fn ask<Answer>(
        &self,
        limit: Duration,
        cancel: &CancelToken,
        question: impl Future<Output = Result<Answer, ClientError>>,
    ) -> Result<Answer, EngineError> {
        let host = &self.endpoint.host;
        self.wait_for(limit, cancel, async {
            question.await.map_err(|error| explain(&error, host))
        })
    }

    pub(crate) fn request_change<Answer>(
        &self,
        change: Change,
        request: impl AsyncFnOnce(&Docker) -> Result<Answer, ClientError>,
    ) -> Result<Answer, EngineError> {
        let limit = self.limits.choose_for_change(change);
        let host = &self.endpoint.host;
        let answer = self.wait_for(limit, &CancelToken::new(), async {
            let answer = request(&self.client).await;
            answer.map_err(|error| explain_change(&error, host))
        });
        answer.map_err(|error| match error {
            EngineError::TooSlow { .. } | EngineError::Cancelled => EngineError::OutcomeUnknown {
                cause: Box::new(error),
            },
            other => other,
        })
    }

    pub(in crate::providers::docker) fn wait_for<Answer>(
        &self,
        limit: Duration,
        cancel: &CancelToken,
        question: impl Future<Output = Result<Answer, EngineError>>,
    ) -> Result<Answer, EngineError> {
        self.runtime.wait_for(limit, cancel, question)
    }
}

fn ask_docker_program(
    arguments: &[&OsStr],
    limit: Duration,
    cancel: &CancelToken,
) -> Result<Vec<u8>, ProbeError> {
    probe(Program::Docker, arguments, None, limit, cancel)
}
