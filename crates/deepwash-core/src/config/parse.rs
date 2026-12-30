use std::path::{Component, Path, PathBuf};

use toml_edit::{DocumentMut, Item};

use super::spelling::find_nearest_key;
use super::{Config, ConfigError, Loaded, ThemeChoice};

pub(super) fn parse_config(text: &str, home: &Path, file: &Path) -> Loaded {
    let mut loaded = Loaded::default();
    let document = match text.parse::<DocumentMut>() {
        Ok(document) => document,
        Err(error) => {
            loaded.broken = Some(ConfigError::InvalidSyntax {
                file: file.to_path_buf(),
                message: error.to_string(),
            });
            return loaded;
        }
    };
    let reader = Reader { home, file };
    for (key, item) in document.iter() {
        if let Err(error) = reader.read_setting(&mut loaded, key, item) {
            loaded.broken.get_or_insert(error);
        }
    }
    loaded
}

pub(super) fn expand_home(path: &Path, home: &Path) -> PathBuf {
    match path.strip_prefix("~") {
        Ok(rest) if rest.as_os_str().is_empty() => home.to_path_buf(),
        Ok(rest) => home.join(rest),
        Err(_) => path.to_path_buf(),
    }
}

pub(super) fn check_path(
    expanded: &Path,
    written: &Path,
    key: &'static str,
    file: &Path,
) -> Result<PathBuf, ConfigError> {
    let file = file.to_path_buf();
    let path = written.to_path_buf();
    if !expanded.is_absolute() {
        return Err(ConfigError::RelativePath { file, key, path });
    }
    if expanded
        .components()
        .any(|component| component == Component::ParentDir)
    {
        return Err(ConfigError::ParentStep { file, key, path });
    }
    Ok(expanded.to_path_buf())
}

struct Reader<'a> {
    home: &'a Path,
    file: &'a Path,
}

impl Reader<'_> {
    fn read_setting(&self, loaded: &mut Loaded, key: &str, item: &Item) -> Result<(), ConfigError> {
        let Config {
            keep,
            purge_paths,
            recent_days,
            stopped_days,
            cache_days,
            threads,
            theme,
            reduced_motion,
        } = &mut loaded.config;
        match key {
            "keep" => self.read_paths("keep", item, keep)?,
            "purge_paths" => self.read_paths("purge_paths", item, purge_paths)?,
            "recent_days" => *recent_days = self.read_days("recent_days", item)?,
            "stopped_days" => *stopped_days = self.read_days("stopped_days", item)?,
            "cache_days" => *cache_days = self.read_days("cache_days", item)?,
            "threads" => *threads = Some(self.read_thread_count(item)?),
            "theme" => *theme = self.read_theme(item)?,
            "reduced_motion" => *reduced_motion = self.read_switch("reduced_motion", item)?,
            unknown => {
                return Err(ConfigError::UnknownKey {
                    file: self.file.to_path_buf(),
                    key: unknown.escape_debug().to_string(),
                    nearest: find_nearest_key(unknown),
                });
            }
        }
        Ok(())
    }

    fn read_paths(
        &self,
        key: &'static str,
        item: &Item,
        paths: &mut Vec<PathBuf>,
    ) -> Result<(), ConfigError> {
        let expected = "a list of paths";
        let values = item.as_array().ok_or_else(|| self.reject(key, expected))?;
        let mut first_error = Ok(());
        for value in values {
            match value.as_str() {
                Some(text) => match self.resolve_path(key, Path::new(text)) {
                    Ok(path) => paths.push(path),
                    Err(error) => first_error = first_error.and(Err(error)),
                },
                None => first_error = first_error.and(Err(self.reject(key, expected))),
            }
        }
        first_error
    }

    fn resolve_path(&self, key: &'static str, path: &Path) -> Result<PathBuf, ConfigError> {
        check_path(&expand_home(path, self.home), path, key, self.file)
    }

    fn read_days(&self, key: &'static str, item: &Item) -> Result<u32, ConfigError> {
        item.as_integer()
            .and_then(|days| u32::try_from(days).ok())
            .ok_or_else(|| self.reject(key, "a number of days, 0 or more"))
    }

    fn read_thread_count(&self, item: &Item) -> Result<usize, ConfigError> {
        item.as_integer()
            .and_then(|count| usize::try_from(count).ok())
            .filter(|count| *count > 0)
            .ok_or_else(|| self.reject("threads", "a number of threads, 1 or more"))
    }

    fn read_theme(&self, item: &Item) -> Result<ThemeChoice, ConfigError> {
        match item.as_str() {
            Some("auto") => Ok(ThemeChoice::Auto),
            Some("dark") => Ok(ThemeChoice::Dark),
            Some("light") => Ok(ThemeChoice::Light),
            _ => Err(self.reject("theme", "\"auto\", \"dark\" or \"light\"")),
        }
    }

    fn read_switch(&self, key: &'static str, item: &Item) -> Result<bool, ConfigError> {
        item.as_bool()
            .ok_or_else(|| self.reject(key, "true or false"))
    }

    fn reject(&self, key: &'static str, expected: &'static str) -> ConfigError {
        ConfigError::InvalidValue {
            file: self.file.to_path_buf(),
            key,
            expected,
        }
    }
}
