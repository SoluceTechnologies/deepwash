use std::ops::Add;

use deepwash_core::model::{Size, Tool};
use deepwash_core::rules::Family;
use serde::Serialize;

use super::document::{Document, ErrorEntry, Totals};
use super::engine::EngineEntry;
use super::entries::SizeEntry;
use crate::commands::{OverviewReport, ToolReport};
use crate::run::{Counted, Reclaimable, Summary};

#[derive(Debug, Serialize)]
pub struct OverviewEntry {
    pub free_space: Option<u64>,
    pub total_space: Option<u64>,
    pub tools: Vec<ToolEntry>,
}

#[derive(Debug, Serialize)]
pub struct ToolEntry {
    pub tool: &'static str,
    pub could_be_freed: Option<CountedEntry>,
    pub goes_to_the_trash: Option<bool>,
    pub ticked: Option<CountedEntry>,
    pub not_available: Option<usize>,
    pub problem: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub families: Option<Vec<FamilyEntry>>,
}

#[derive(Debug, Serialize)]
pub struct FamilyEntry {
    pub family: &'static str,
    pub could_be_freed: CountedEntry,
}

#[derive(Debug, Serialize)]
pub struct CountedEntry {
    pub items: usize,
    pub size: SizeEntry,
}

impl From<Counted> for CountedEntry {
    fn from(counted: Counted) -> Self {
        Self {
            items: counted.items,
            size: counted.size.into(),
        }
    }
}

impl From<&Reclaimable> for CountedEntry {
    fn from(reclaimable: &Reclaimable) -> Self {
        Self {
            items: reclaimable.items,
            size: reclaimable.size.into(),
        }
    }
}

pub fn describe_overview_as_document(report: &OverviewReport) -> Document {
    let findings = || report.iterate_findings();
    let summaries: Vec<Summary> = findings().map(Summary::read).collect();
    let sum = |count: fn(&Summary) -> usize| summaries.iter().map(count).sum();
    let ticked = summaries.iter().map(|summary| summary.ticked.size);
    let engines = findings().flat_map(|findings| &findings.engines);
    let engines: Vec<EngineEntry> = engines.map(EngineEntry::from).collect();
    let warnings = report.list_warnings().into_iter().map(str::to_string);
    let notes = findings().flat_map(|findings| findings.plan.notes.clone());
    let is_incomplete = findings().any(|findings| findings.plan.is_incomplete)
        || report.iterate_failures().next().is_some();
    let failures = report.iterate_failures();
    let failures = failures.map(|(_, failure)| ErrorEntry::from(failure));
    Document {
        errors: if summaries.is_empty() {
            failures.collect()
        } else {
            Vec::new()
        },
        engines: (!engines.is_empty()).then_some(engines),
        totals: Totals {
            items: sum(|summary| summary.could_be_freed.items),
            skipped: sum(|summary| summary.not_available),
            ticked: sum(|summary| summary.ticked.items),
            ticked_size: ticked.fold(Size::Exact(0), Size::add).into(),
            ..Totals::default()
        },
        notes: warnings.chain(notes).collect(),
        overview: Some(OverviewEntry {
            free_space: report.free_space,
            total_space: report.total_space,
            tools: report.tools.iter().map(describe_tool).collect(),
        }),
        dry_run: Some(true),
        incomplete: Some(is_incomplete),
        ..Document::new(None)
    }
}

fn describe_tool(report: &ToolReport) -> ToolEntry {
    let summary = report.outcome.as_ref().ok().map(Summary::read);
    let summary = summary.as_ref();
    let failure = report.outcome.as_ref().err();
    let could_be_freed = summary.map(|summary| &summary.could_be_freed);
    let families = could_be_freed.filter(|_| report.tool == Tool::Clean);
    ToolEntry {
        tool: report.tool.name(),
        could_be_freed: could_be_freed.map(CountedEntry::from),
        goes_to_the_trash: could_be_freed.map(|freed| freed.goes_to_the_trash),
        families: families.map(describe_families),
        ticked: summary.map(|summary| summary.ticked.into()),
        not_available: summary.map(|summary| summary.not_available),
        problem: failure.map(|failure| ErrorEntry::from(failure).message),
    }
}

fn describe_families(could_be_freed: &Reclaimable) -> Vec<FamilyEntry> {
    let families = could_be_freed.families.iter();
    let describe = |(family, counted): &(Family, Counted)| FamilyEntry {
        family: family.name(),
        could_be_freed: (*counted).into(),
    };
    families.map(describe).collect()
}
