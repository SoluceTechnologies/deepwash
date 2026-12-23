use super::folders::FolderSet;
use super::samples::Samples;
use crate::platform::{
    ALL_LISTING_ATTRIBUTES, AttributeSet, NAME_AND_TYPE_ATTRIBUTES, PassResult, run_listing_pass,
};

struct BulkPass {
    attributes: AttributeSet,
    attributes_name: &'static str,
    buffer_kibibytes: usize,
}

const PRODUCTION_PASS: BulkPass = BulkPass {
    attributes: ALL_LISTING_ATTRIBUTES,
    attributes_name: "all attributes",
    buffer_kibibytes: 32,
};

const NAME_AND_TYPE_PASS: BulkPass = BulkPass {
    attributes: NAME_AND_TYPE_ATTRIBUTES,
    attributes_name: "name and type only",
    ..PRODUCTION_PASS
};

const WIDE_FOLDER_PASSES: [BulkPass; 3] = [
    PRODUCTION_PASS,
    BulkPass {
        buffer_kibibytes: 128,
        ..PRODUCTION_PASS
    },
    BulkPass {
        buffer_kibibytes: 256,
        ..PRODUCTION_PASS
    },
];

pub fn time_system_calls(tree: &FolderSet, wide_folder: &FolderSet, samples: &mut Samples) {
    if let Some(result) = time_pass(tree, "tree", &PRODUCTION_PASS, samples) {
        record_other_calls(tree, &result, samples);
    }
    time_pass(tree, "tree", &NAME_AND_TYPE_PASS, samples);
    for pass in &WIDE_FOLDER_PASSES {
        time_pass(wide_folder, "wide folder", pass, samples);
    }
}

fn time_pass(
    set: &FolderSet,
    set_name: &str,
    pass: &BulkPass,
    samples: &mut Samples,
) -> Option<PassResult> {
    let name = format!(
        "getattrlistbulk, {set_name}, {}, {} KiB",
        pass.attributes_name, pass.buffer_kibibytes
    );
    if samples.has_failed(&name) {
        return None;
    }
    match run_listing_pass(
        &set.folders,
        set.entries,
        pass.attributes,
        pass.buffer_kibibytes,
    ) {
        Ok(result) => {
            samples.note(format!("{name}: {} calls", result.list_calls));
            samples.add(name, result.list);
            Some(result)
        }
        Err(error) => {
            samples.fail(name, error);
            None
        }
    }
}

fn record_other_calls(tree: &FolderSet, result: &PassResult, samples: &mut Samples) {
    let subfolders: usize = tree
        .folders
        .iter()
        .map(|folder| folder.subfolder_names.len())
        .sum();
    samples.note(format!("subfolders: {subfolders}"));
    for (name, duration) in [
        ("openat, tree", result.open),
        ("fstatfs, tree", result.describe_filesystem),
        ("fstat, tree", result.describe_folder),
        ("close, tree", result.close),
        ("fstatat, tree subfolders", result.describe_subfolders),
    ] {
        samples.add(name.to_string(), duration);
    }
}
