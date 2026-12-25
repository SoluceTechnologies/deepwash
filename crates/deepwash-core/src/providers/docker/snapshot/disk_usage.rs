use std::collections::HashMap;
use std::ffi::OsStr;

use bollard::ClientVersion;
use bollard::query_parameters::DataUsageOptions;

use super::facts::CacheInfo;
use super::notes::Notes;
use super::program_report::{list_program_arguments, read_report};
use super::usage_answer::read_answer;
use crate::exec::{EngineError, ProbeError};
use crate::model::{CancelToken, Size};
use crate::providers::docker::{Engine, podman};

const FIRST_DETAILED_ANSWER: ClientVersion = ClientVersion {
    major_version: 1,
    minor_version: 52,
};
const ONLY_VOLUMES_AND_CACHE: &str = "&type=volume&type=build-cache";

pub type VolumeUses = HashMap<String, VolumeUse>;

pub struct VolumeUse {
    pub size: Size,
    pub counted_containers: u64,
}

#[derive(Default)]
pub struct DiskUsage {
    pub volumes: Option<VolumeUses>,
    pub cache: Option<Vec<CacheInfo>>,
}

impl Engine {
    pub(super) fn measure_disk_usage(
        &self,
        notes: &mut Notes,
        cancel: &CancelToken,
    ) -> Result<DiskUsage, EngineError> {
        let has_cache = podman::has_build_cache(self.endpoint.kind);
        let missing = if has_cache {
            "Build cache and volume sizes are"
        } else {
            "Volume sizes are"
        };
        let answer = if self.speaks_at_least(&FIRST_DETAILED_ANSWER) {
            self.ask_engine(cancel).map_err(|error| match error {
                EngineError::Cancelled => None,
                other => Some(other.to_string()),
            })
        } else {
            self.ask_docker_program(cancel)
        };
        let mut usage = match answer {
            Ok(usage) => usage,
            Err(None) => return Err(EngineError::Cancelled),
            Err(Some(reason)) => {
                notes.tell_what_is_missing(format!("{missing} not available: {reason}"));
                return Ok(DiskUsage::default());
            }
        };
        if !has_cache {
            usage.cache = None;
        } else if usage.cache.is_none() {
            let missing = "Build cache is not available: the engine did not describe all of it";
            notes.tell_what_is_missing(missing);
        }
        if usage.volumes.is_none() {
            let missing = "Volume sizes are not available: the engine did not give all of them";
            notes.tell_what_is_missing(missing);
        }
        Ok(usage)
    }

    fn ask_engine(&self, cancel: &CancelToken) -> Result<DiskUsage, EngineError> {
        let client = self.client.clone().with_request_modifier(|mut request| {
            let question = format!("{}{ONLY_VOLUMES_AND_CACHE}", request.uri());
            if let Ok(question) = question.parse() {
                *request.uri_mut() = question;
            }
            request
        });
        let question = client.df(Some(DataUsageOptions {
            verbose: true,
            ..DataUsageOptions::default()
        }));
        self.ask(self.limits.disk_usage, cancel, question)
            .map(read_answer)
    }

    fn ask_docker_program(&self, cancel: &CancelToken) -> Result<DiskUsage, Option<String>> {
        let Some(arguments) = list_program_arguments(&self.endpoint) else {
            let reason = "an engine this old gives them to the docker program only, which is not used over ssh";
            return Err(Some(reason.into()));
        };
        let arguments: Vec<&OsStr> = arguments.iter().map(AsRef::as_ref).collect();
        match (self.ask_program)(&arguments, self.limits.disk_usage, cancel) {
            Ok(report) => read_report(&report)
                .ok_or_else(|| Some("the answer of the docker program was not understood".into())),
            Err(ProbeError::Cancelled { .. }) => Err(None),
            Err(error) => Err(Some(error.to_string())),
        }
    }
}
