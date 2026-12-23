use std::path::Path;

use toml_edit::{Array, DocumentMut, RawString, Value};

use super::parse::parse_config;
use super::{ConfigError, Loaded};

const DEFAULT_INDENT: &str = "    ";
const BYTE_ORDER_MARK: &str = "\u{feff}";

pub(super) fn append_to_keep(text: &str, path: &str, file: &Path) -> Result<String, ConfigError> {
    let (byte_order_mark, text) = match text.strip_prefix(BYTE_ORDER_MARK) {
        Some(rest) => (BYTE_ORDER_MARK, rest),
        None => ("", text),
    };
    let uses_windows_lines = text.contains("\r\n");
    let mut updated = edit_document(&end_last_line(text), path, file)?.replace("\r\n", "\n");
    if uses_windows_lines {
        updated = updated.replace('\n', "\r\n");
    }
    Ok(format!("{byte_order_mark}{updated}"))
}

pub(super) fn check_only_keep_grew(
    before: &Loaded,
    updated: &str,
    added: &Path,
    home: &Path,
    file: &Path,
) -> Result<(), ConfigError> {
    let after = parse_config(updated, home, file);
    let mut expected = before.config.clone();
    expected.keep.push(added.to_path_buf());
    if after.broken.is_none() && after.config == expected && after.warnings == before.warnings {
        return Ok(());
    }
    Err(ConfigError::UnsafeEdit {
        file: file.to_path_buf(),
    })
}

fn end_last_line(text: &str) -> String {
    let mut text = text.replace("\r\n", "\n");
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

fn edit_document(text: &str, path: &str, file: &Path) -> Result<String, ConfigError> {
    let mut document = text
        .parse::<DocumentMut>()
        .map_err(|error| ConfigError::InvalidSyntax {
            file: file.to_path_buf(),
            message: error.to_string(),
        })?;
    if !document.contains_key("keep") {
        add_empty_keep(&mut document);
    }
    let keep = document
        .get_mut("keep")
        .and_then(|item| item.as_array_mut())
        .ok_or_else(|| ConfigError::InvalidValue {
            file: file.to_path_buf(),
            key: "keep",
            expected: "a list of paths",
        })?;
    append_keeping_layout(keep, path);
    Ok(document.to_string())
}

fn add_empty_keep(document: &mut DocumentMut) {
    let is_first_key = document.is_empty();
    document.insert("keep", toml_edit::value(Array::new()));
    if !is_first_key {
        return;
    }
    let header = read_raw(Some(document.trailing())).to_owned();
    if let Some(mut key) = document.key_mut("keep") {
        key.leaf_decor_mut().set_prefix(header);
        document.set_trailing("");
    }
}

fn append_keeping_layout(keep: &mut Array, path: &str) {
    let last_index = keep.len().checked_sub(1);
    let last = last_index.and_then(|index| keep.get(index));
    let last_prefix = read_raw(last.and_then(|value| value.decor().prefix()));
    let last_suffix = read_raw(last.and_then(|value| value.decor().suffix()));
    let end_of_list = format!("{last_suffix}{}", read_raw(Some(keep.trailing())));
    let Some((comments, closing_indent)) = end_of_list.rsplit_once('\n') else {
        keep.push(path);
        return;
    };
    let indent = last_prefix
        .rsplit_once('\n')
        .map_or(DEFAULT_INDENT, |(_, indent)| indent);
    let added = Value::from(path).decorated(format!("{comments}\n{indent}"), "");
    let trailing = format!("\n{closing_indent}");
    if let Some(value) = last_index.and_then(|index| keep.get_mut(index)) {
        value.decor_mut().set_suffix("");
    }
    keep.push_formatted(added);
    keep.set_trailing(trailing);
    keep.set_trailing_comma(true);
}

fn read_raw(raw: Option<&RawString>) -> &str {
    raw.and_then(RawString::as_str).unwrap_or_default()
}
