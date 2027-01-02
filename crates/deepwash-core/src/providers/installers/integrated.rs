use std::io::{self, Read};
use std::path::{Path, PathBuf};

use super::folders::list_whole;
use crate::platform::{
    Dirs, Kind, VariableLookup, normalize_for_comparison, open_ordinary_file, resolve_path,
};

const END_OF_A_LAUNCHER: &str = ".desktop";
const KEYS: [&str; 2] = ["Exec", "TryExec"];
const FOLDERS_OF_PROGRAMS: [&str; 2] = [".local/bin", "bin"];
const LONGEST_LAUNCHER: u64 = 1024 * 1024;
const MOST_LAUNCHERS: usize = 20_000;
const DEEPEST_FOLDER: usize = 4;

#[derive(Default)]
pub struct Launchers {
    commands: Vec<String>,
    places: Vec<PathBuf>,
    count: usize,
}

impl Launchers {
    pub fn read(
        dirs: &Dirs,
        variables: VariableLookup,
        searched: &[PathBuf],
    ) -> Result<Self, String> {
        let mut launchers = Self::default();
        let moved = variables("XDG_DATA_HOME").map(PathBuf::from);
        let data = moved.into_iter().chain([dirs.home.join(".local/share")]);
        for folder in data {
            launchers.read_folder(&folder.join("applications"), DEEPEST_FOLDER)?;
        }
        let settings = dirs.config.parent().map(Path::to_path_buf);
        for folder in settings.into_iter().chain([dirs.home.join(".config")]) {
            launchers.read_folder(&folder.join("autostart"), 1)?;
        }
        for folder in searched {
            launchers.read_folder(folder, 1)?;
        }
        for folder in FOLDERS_OF_PROGRAMS {
            launchers.read_links(&dirs.home.join(folder))?;
        }
        let home = &dirs.home;
        let commands = launchers.commands.iter();
        let named = commands.flat_map(|command| list_places(command, home));
        let named = named.filter_map(|place| resolve_path(&place).ok());
        let named: Vec<PathBuf> = named
            .map(|place| normalize_for_comparison(&place))
            .collect();
        launchers.places.extend(named);
        Ok(launchers)
    }

    pub fn start(&self, file: &Path) -> bool {
        let place = normalize_for_comparison(file);
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let name = simplify(&name);
        let mut commands = self.commands.iter();
        self.places.contains(&place) || commands.any(|command| simplify(command).contains(&name))
    }

    fn read_folder(&mut self, folder: &Path, levels: usize) -> Result<(), String> {
        for (path, kind) in list(folder)? {
            let is_a_launcher = path.to_string_lossy().ends_with(END_OF_A_LAUNCHER);
            if is_a_launcher && kind != Kind::Dir {
                self.count += 1;
                if self.count > MOST_LAUNCHERS {
                    return Err("there are too many launchers".into());
                }
                let text = read_text(&path).map_err(|error| explain(&path, &error))?;
                self.commands.extend(list_commands(&text));
            } else if levels > 1 && path.is_dir() {
                self.read_folder(&path, levels - 1)?;
            }
        }
        Ok(())
    }

    fn read_links(&mut self, folder: &Path) -> Result<(), String> {
        let links = list(folder)?.into_iter();
        let links = links.filter(|(_, kind)| *kind == Kind::Symlink);
        let places = links.filter_map(|(link, _)| resolve_path(&link).ok());
        self.places
            .extend(places.map(|place| normalize_for_comparison(&place)));
        Ok(())
    }
}

fn list(folder: &Path) -> Result<Vec<(PathBuf, Kind)>, String> {
    let missing = [io::ErrorKind::NotFound, io::ErrorKind::NotADirectory];
    let found = resolve_path(folder).and_then(|real| list_whole(&real));
    match found {
        Ok(entries) => {
            let entries = entries.into_iter();
            Ok(entries
                .map(|entry| (folder.join(&entry.name), entry.meta.kind))
                .collect())
        }
        Err(error) if missing.contains(&error.kind()) => Ok(Vec::new()),
        Err(error) => Err(explain(folder, &error)),
    }
}

fn read_text(launcher: &Path) -> io::Result<String> {
    let file = match open_ordinary_file(launcher) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(String::new()),
        opened => opened?,
    };
    let mut text = Vec::new();
    file.take(LONGEST_LAUNCHER + 1).read_to_end(&mut text)?;
    if text.len() as u64 > LONGEST_LAUNCHER {
        return Err(io::Error::other("it is too long"));
    }
    Ok(String::from_utf8_lossy(&text).into_owned())
}

fn explain(path: &Path, error: &io::Error) -> String {
    format!("'{}' cannot be read: {error}", path.display())
}

fn list_commands(text: &str) -> impl Iterator<Item = String> {
    let lines = text.lines().filter_map(|line| line.split_once('='));
    let commands = lines.filter(|(key, _)| KEYS.contains(&key.trim()));
    commands.map(|(_, command)| command.replace("\\s", " ").replace("%%", "%"))
}

fn list_places(command: &str, home: &Path) -> Vec<PathBuf> {
    let parts = command.split('"').enumerate();
    let words = parts.flat_map(|(position, part)| {
        if position % 2 == 1 {
            vec![part]
        } else {
            part.split_whitespace().collect()
        }
    });
    let places = words.filter_map(|word| {
        let word = word.replace('\\', "");
        let below = word.strip_prefix("~/").or(word.strip_prefix("$HOME/"));
        below
            .map(|below| home.join(below))
            .or_else(|| Some(PathBuf::from(&word)))
            .filter(|place| place.is_absolute())
    });
    places.collect()
}

fn simplify(text: &str) -> String {
    text.replace('\\', "").to_lowercase()
}
