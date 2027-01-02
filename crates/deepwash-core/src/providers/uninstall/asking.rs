use super::advice::Advice;
use super::computer::Computer;
use super::objection::Objection;
use crate::applications::{Application, Source};
use crate::exec::{NoRemoval, OwnerFolders, OwnerOffer, Wanted};
use crate::model::OwnerCommand;
use crate::platform::resolve_path;
use crate::safety::System;

const FLATPAK_OF_THE_SYSTEM: &str = "var/lib/flatpak";
const FLATPAK_OF_THE_USER: &str = ".local/share/flatpak";
const APPLICATIONS_OF_FLATPAK: &str = "app";
const FOLDER_OF_LOCAL_DATA: [&str; 2] = ["AppData", "Local"];
pub(super) const OF_THIS_COMPUTER: &str = ":native";

impl Computer<'_> {
    pub(super) fn ask_what_goes(
        &self,
        application: &Application,
        command: OwnerCommand,
        name: &str,
    ) -> Result<OwnerOffer, Objection> {
        let source = application.source;
        let wanted = match source {
            Source::Flatpak { user } => self.find_deployment(application, name, user)?,
            _ => Wanted {
                name: if source == Source::Apt && !name.contains(':') {
                    format!("{name}{OF_THIS_COMPUTER}")
                } else {
                    name.to_string()
                },
                installation: None,
                what_is_known: None,
            },
        };
        let answer = self.offer((command, self.system), &wanted);
        let advise = || Advice::about(source, name);
        answer.map_err(|problem| match problem {
            _ if self.cancel.is_cancelled() => Objection::Stopped,
            NoRemoval::NoProgram(program) => Objection::NoProgram {
                program,
                advice: advise(),
            },
            NoRemoval::NotInstalled => Objection::NotInstalled,
            NoRemoval::Unknown(cause) if source == Source::Dnf => {
                Objection::Unknown(format!("{cause}{}", advise()))
            }
            NoRemoval::Unknown(cause) => Objection::Unknown(cause),
        })
    }

    pub(super) fn offer(
        &self,
        command: (OwnerCommand, System),
        wanted: &Wanted,
    ) -> Result<OwnerOffer, NoRemoval> {
        let local_data = FOLDER_OF_LOCAL_DATA
            .iter()
            .fold(self.home.to_path_buf(), |folder, name| folder.join(name));
        let folders = OwnerFolders {
            home: self.home,
            local_data: &local_data,
            only_entry: None,
        };
        let cancel = self.cancel;
        self.tools.offer_removal(command, wanted, &folders, cancel)
    }

    fn find_deployment(
        &self,
        application: &Application,
        reference: &str,
        user: bool,
    ) -> Result<Wanted, Objection> {
        let usual = if user {
            self.home.join(FLATPAK_OF_THE_USER)
        } else {
            self.tools.root().join(FLATPAK_OF_THE_SYSTEM)
        };
        let usual = resolve_path(&usual).map_err(|_| Objection::AnotherInstallation)?;
        let own_folder = usual.join(APPLICATIONS_OF_FLATPAK).join(reference);
        let place = application.place.as_deref();
        let place = place.filter(|place| place.parent() == Some(own_folder.as_path()));
        let known = place.and_then(|place| place.to_str());
        let installation = usual.to_str().zip(known);
        let (installation, known) = installation.ok_or(Objection::AnotherInstallation)?;
        Ok(Wanted {
            name: reference.to_string(),
            installation: user.then(|| installation.to_string()),
            what_is_known: Some(known.to_string()),
        })
    }
}
