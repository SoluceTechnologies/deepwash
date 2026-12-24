use std::collections::HashMap;

use bollard::models::SystemDataUsageResponse;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::dates::read_date;
use super::disk_usage::DiskUsage;
use super::facts::{CacheInfo, read_size};
use crate::model::Size;

#[derive(Deserialize)]
struct UsedVolume {
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "UsageData")]
    usage: Option<VolumeUsage>,
}

#[derive(Deserialize)]
struct VolumeUsage {
    #[serde(rename = "Size")]
    size: i64,
}

#[derive(Deserialize)]
struct CacheRecord {
    #[serde(rename = "ID")]
    id: String,
    #[serde(rename = "InUse")]
    in_use: bool,
    #[serde(rename = "Shared")]
    shared: bool,
    #[serde(rename = "Size")]
    size: Option<i64>,
    #[serde(rename = "CreatedAt")]
    created: Option<String>,
    #[serde(rename = "LastUsedAt")]
    last_used: Option<String>,
}

pub fn read_answer(answer: SystemDataUsageResponse) -> DiskUsage {
    let volumes = answer.volume_usage;
    let cache = answer.build_cache_usage;
    let volumes = volumes.and_then(|usage| read_complete_list(usage.items, usage.total_count));
    let cache = cache.and_then(|usage| read_complete_list(usage.items, usage.total_count));
    DiskUsage {
        volume_sizes: volumes.map(list_volume_sizes),
        cache: cache.map(|records| records.into_iter().map(describe_cache).collect()),
    }
}

fn read_complete_list<Item: DeserializeOwned>(
    items: Option<Vec<Value>>,
    total: Option<i64>,
) -> Option<Vec<Item>> {
    let items = items.unwrap_or_default();
    if usize::try_from(total.unwrap_or(0)) != Ok(items.len()) {
        return None;
    }
    let read = items.into_iter().map(serde_json::from_value);
    read.collect::<Result<_, _>>().ok()
}

fn list_volume_sizes(volumes: Vec<UsedVolume>) -> HashMap<String, Size> {
    let describe = |volume: UsedVolume| {
        let size = read_size(volume.usage.map(|usage| usage.size));
        (volume.name, size)
    };
    volumes.into_iter().map(describe).collect()
}

fn describe_cache(record: CacheRecord) -> CacheInfo {
    CacheInfo {
        id: record.id,
        size: read_size(record.size),
        in_use: record.in_use,
        shared: record.shared,
        last_used: record.last_used.as_deref().and_then(read_date),
        created: record.created.as_deref().and_then(read_date),
    }
}
