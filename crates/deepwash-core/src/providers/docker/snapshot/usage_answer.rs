use bollard::models::SystemDataUsageResponse;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::dates::read_date;
use super::disk_usage::{DiskUsage, VolumeUse, VolumeUses};
use super::facts::{CacheInfo, read_size};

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
    #[serde(rename = "RefCount", default)]
    references: i64,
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
        volumes: volumes.map(list_volume_uses),
        cache: cache.and_then(|records| records.into_iter().map(describe_cache).collect()),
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

fn list_volume_uses(volumes: Vec<UsedVolume>) -> VolumeUses {
    let describe = |volume: UsedVolume| {
        let usage = volume.usage.as_ref();
        let described = VolumeUse {
            size: read_size(usage.map(|usage| usage.size)),
            counted_containers: usage.map_or(0, |usage| usage.references.try_into().unwrap_or(0)),
        };
        (volume.name, described)
    };
    volumes.into_iter().map(describe).collect()
}

fn describe_cache(record: CacheRecord) -> Option<CacheInfo> {
    let last_used = record.last_used.unwrap_or_default();
    let created = record.created.unwrap_or_default();
    Some(CacheInfo {
        id: record.id,
        size: read_size(record.size),
        in_use: record.in_use,
        shared: record.shared,
        last_used: read_date(&last_used).ok()?,
        created: read_date(&created).ok().flatten(),
    })
}
