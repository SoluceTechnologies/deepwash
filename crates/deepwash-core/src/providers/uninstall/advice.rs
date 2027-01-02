use std::fmt::{self, Display, Formatter};

use crate::applications::Source;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Advice(Option<String>);

const LISTS_AND_ASKS: &str =
    "It lists every package that goes, also those that need this one, and asks first";

impl Advice {
    pub fn about(source: Source, name: &str) -> Self {
        let command = match source {
            Source::Apt => format!("sudo apt-get remove {name}'. {LISTS_AND_ASKS}"),
            Source::Dnf => format!(
                "sudo dnf remove --setopt=clean_requirements_on_remove=False {name}'. {LISTS_AND_ASKS}"
            ),
            Source::Zypper => {
                format!("sudo zypper remove --no-clean-deps {name}'. {LISTS_AND_ASKS}")
            }
            Source::Pacman => format!(
                "sudo pacman -R {name}'. It removes this package alone, asks first, and refuses when another one needs it"
            ),
            Source::Cask => format!(
                "HOMEBREW_NO_AUTOREMOVE=1 brew uninstall --cask {name}'. It deletes the application and whatever the cask names, without a list. Without this variable it also uninstalls formulae that nothing needs any more. 'brew cat --cask {name}' shows the instructions first"
            ),
            Source::Snap
            | Source::Flatpak { .. }
            | Source::AppImage
            | Source::DesktopEntry
            | Source::Bundle
            | Source::Registered
            | Source::Store => return Self(None),
        };
        Self(Some(command))
    }
}

impl Display for Advice {
    fn fmt(&self, formatter: &mut Formatter) -> fmt::Result {
        match &self.0 {
            Some(command) => write!(formatter, ". To remove it yourself, type '{command}"),
            None => Ok(()),
        }
    }
}
