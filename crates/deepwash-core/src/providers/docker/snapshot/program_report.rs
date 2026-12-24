use std::ffi::OsString;

use serde::Deserialize;

use super::dates::read_date_of_the_program;
use super::disk_usage::DiskUsage;
use super::facts::CacheInfo;
use super::human_size::read_human_size;
use crate::providers::docker::Endpoint;
use crate::providers::docker::address::Address;

const QUESTION: [&str; 5] = ["system", "df", "--verbose", "--format", "{{json .}}"];
const IN_USE_MARK: char = '*';

#[derive(Deserialize)]
struct ProgramReport {
    #[serde(rename = "Volumes")]
    volumes: Vec<ReportedVolume>,
    #[serde(rename = "BuildCache")]
    cache: Vec<ReportedCache>,
}

#[derive(Deserialize)]
struct ReportedVolume {
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "Size")]
    size: String,
}

#[derive(Deserialize)]
struct ReportedCache {
    #[serde(rename = "ID")]
    id: String,
    #[serde(rename = "InUse")]
    in_use: String,
    #[serde(rename = "Shared")]
    shared: String,
    #[serde(rename = "Size")]
    size: String,
    #[serde(rename = "CreatedAt")]
    created: String,
    #[serde(rename = "LastUsedAt")]
    last_used: String,
}

pub fn list_program_arguments(endpoint: &Endpoint) -> Option<Vec<OsString>> {
    if let Address::Ssh(_) = endpoint.access.address {
        return None;
    }
    let mut arguments: Vec<OsString> = vec!["--host".into(), endpoint.host.clone().into()];
    if let Some(files) = &endpoint.access.certificates {
        arguments.push("--tlsverify".into());
        for (option, file) in [
            ("--tlscacert", &files.authority),
            ("--tlscert", &files.certificate),
            ("--tlskey", &files.key),
        ] {
            arguments.extend([option.into(), file.into()]);
        }
    }
    arguments.extend(QUESTION.map(OsString::from));
    Some(arguments)
}

pub fn read_report(written: &[u8]) -> Option<DiskUsage> {
    let report: ProgramReport = serde_json::from_slice(written).ok()?;
    let sizes = report.volumes.into_iter();
    let sizes = sizes.map(|volume| (volume.name, read_human_size(&volume.size)));
    let cache: Option<Vec<CacheInfo>> = report.cache.into_iter().map(describe_cache).collect();
    Some(DiskUsage {
        volume_sizes: Some(sizes.collect()),
        cache,
    })
}

fn describe_cache(record: ReportedCache) -> Option<CacheInfo> {
    let marked_id = record.id.strip_suffix(IN_USE_MARK);
    Some(CacheInfo {
        in_use: record.in_use.parse::<bool>().ok()? || marked_id.is_some(),
        shared: record.shared.parse().ok()?,
        size: read_human_size(&record.size),
        last_used: read_date_of_the_program(&record.last_used),
        created: read_date_of_the_program(&record.created),
        id: marked_id.unwrap_or(&record.id).into(),
    })
}
