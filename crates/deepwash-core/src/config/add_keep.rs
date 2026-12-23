use std::path::Path;

use toml_edit::{Array, DocumentMut, RawString, Value};

use super::ConfigError;
use super::load::{locate_config_file, read_text};
use super::parse::{expand_home, parse_config};
use crate::exec::replace_file;
use crate::platform::Dirs;

const DEFAULT_INDENT: &str = "    ";

pub fn add_keep(dirs: &Dirs, path: &Path) -> Result<(), ConfigError> {
    let file = locate_config_file(dirs);
    let text = read_text(&file)?;
    let loaded = parse_config(&text, &dirs.home, &file);
    if let Some(error) = loaded.broken {
        return Err(error);
    }
    let expanded = expand_home(path, &dirs.home);
    if !expanded.is_absolute() {
        return Err(ConfigError::RelativePath {
            file,
            key: "keep",
            path: path.to_path_buf(),
        });
    }
    let written_path = path.to_str().ok_or_else(|| ConfigError::NotUnicode {
        path: path.to_path_buf(),
    })?;
    if loaded.config.keep.contains(&expanded) {
        return Ok(());
    }
    let updated = append_to_keep(&text, written_path, &file)?;
    replace_file(dirs, &file, updated.as_bytes())?;
    Ok(())
}

fn append_to_keep(text: &str, path: &str, file: &Path) -> Result<String, ConfigError> {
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
