use std::fs;
use std::path::Path;

use crate::applications::LocalPaths;
use crate::platform::{Kind, metadata};

const FOLDER: &str = "fontconfig";
const WRITTEN_BY_NAME: [&str; 2] = ["CACHEDIR.TAG", "fonts.conf"];
const BEFORE_THE_VERSION: &str = ".cache-";
const PROCESSORS: [&str; 6] = ["be32d4", "be32d8", "be64", "le32d4", "le32d8", "le64"];
const LENGTHS_IN_A_NUMBER: [usize; 5] = [8, 4, 4, 4, 12];
const LENGTH_OF_A_HASH: usize = 32;
const MOST_DIGITS: usize = 3;

pub(super) struct FontCaches<'a> {
    common: &'a Path,
    is_an_ordinary_folder: bool,
}

impl<'a> FontCaches<'a> {
    pub fn in_common_data(common: &'a Path, local: &LocalPaths) -> Self {
        let folder = common.join(FOLDER);
        Self {
            common,
            is_an_ordinary_folder: local.resolve(&folder).is_ok_and(|real| real == folder),
        }
    }

    pub fn hold(&self, file: &Path) -> bool {
        let names = file.strip_prefix(self.common).ok().map(Path::iter);
        let names: Vec<_> = names.into_iter().flatten().collect();
        let [folder, name] = names[..] else {
            return false;
        };
        self.is_an_ordinary_folder
            && folder == FOLDER
            && name
                .to_str()
                .is_some_and(|name| is_a_known_file(file, name) || is_a_link_to_a_cache(file, name))
    }
}

fn is_a_known_file(file: &Path, name: &str) -> bool {
    is_written_by_fontconfig(name) && metadata(file).is_ok_and(|found| found.kind == Kind::File)
}

fn is_a_link_to_a_cache(link: &Path, name: &str) -> bool {
    let target = fs::read_link(link).ok();
    let Some(target) = target.as_deref().and_then(Path::to_str) else {
        return false;
    };
    let is_of_the_same_fonts = is_a_cache(name) == Some(true)
        && is_a_cache(target) == Some(true)
        && name_fonts(name) == name_fonts(target);
    is_of_the_same_fonts && is_a_known_file(&link.with_file_name(target), target)
}

fn name_fonts(cache: &str) -> Option<&str> {
    let (fonts, _) = cache.split_once(BEFORE_THE_VERSION)?;
    Some(fonts)
}

fn is_written_by_fontconfig(name: &str) -> bool {
    WRITTEN_BY_NAME.contains(&name) || is_a_cache(name).unwrap_or(false)
}

fn is_a_cache(name: &str) -> Option<bool> {
    let (made_for, version) = name.split_once(BEFORE_THE_VERSION)?;
    let (fonts, processor) = made_for.rsplit_once('-')?;
    let is_a_number = (1..=MOST_DIGITS).contains(&version.len())
        && version.bytes().all(|letter| letter.is_ascii_digit());
    Some(is_a_number && PROCESSORS.contains(&processor) && names_a_folder_of_fonts(fonts))
}

fn names_a_folder_of_fonts(fonts: &str) -> bool {
    let is_hexadecimal = |letter: u8| matches!(letter, b'0'..=b'9' | b'a'..=b'f');
    let parts: Vec<&str> = fonts.split('-').collect();
    let has_a_known_form = match parts[..] {
        [hash] => hash.len() == LENGTH_OF_A_HASH,
        _ => parts.iter().map(|part| part.len()).eq(LENGTHS_IN_A_NUMBER),
    };
    has_a_known_form && parts.iter().all(|part| part.bytes().all(is_hexadecimal))
}
