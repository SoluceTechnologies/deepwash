use std::path::Path;

use super::checks::check_owner;
use super::location::Location;
use super::{Cleared, Gate, Refusal};
use crate::exec::OwnFile;
use crate::model::{FileIdentity, Method};
use crate::platform::Kind;

const NEIGHBOUR_OF_OUR_FOLDER: &str = "neighbour-of-deepwash";

impl Gate {
    pub(crate) fn clear_own_file(&self, file: &OwnFile) -> Result<Cleared, Refusal> {
        let location = self.locate(file.path())?;
        refuse_folder(&location)?;
        self.check_rows_around_our_folder(&location)?;
        let (folder, identity) = (file.folder(), file.identity());
        let cleared =
            self.clear_what_is_not_protected(&location, folder, identity, Method::Delete)?;
        self.check_keep_list(&location)?;
        Ok(cleared)
    }

    fn check_rows_around_our_folder(&self, location: &Location) -> Result<(), Refusal> {
        let (folder, name) = (location.path.parent(), location.path.file_name());
        let neighbour = folder.zip(name).map(|(folder, name)| {
            let neighbour = folder.with_file_name(NEIGHBOUR_OF_OUR_FOLDER);
            neighbour.join(name)
        });
        self.check_protected_path(&neighbour.unwrap_or_default())
            .map_err(|refusal| match refusal {
                Refusal::Protected {
                    folder, overlap, ..
                } => Refusal::Protected {
                    path: location.path.clone(),
                    folder,
                    overlap,
                },
                other => other,
            })
    }

    pub(crate) fn check_is_not_kept(&self, path: &Path) -> Result<(), Refusal> {
        self.check_keep_list(&self.locate(path)?)
    }

    pub(crate) fn check_own_folder(&self, folder: &Path) -> Result<(), Refusal> {
        let location = self.locate(folder)?;
        self.check_sandbox(&location.path)?;
        check_owner(&location.path, &location.meta)?;
        self.check_keep_list(&location)
    }

    pub(crate) fn clear_own_program(
        &self,
        program: &Path,
        identity: FileIdentity,
    ) -> Result<Cleared, Refusal> {
        let location = self.locate(program)?;
        refuse_folder(&location)?;
        let folder = location.path.parent().unwrap_or(&location.path);
        let cleared = self.clear_place(&location, folder, identity, Method::Delete)?;
        self.check_keep_list(&location)?;
        Ok(cleared)
    }
}

fn refuse_folder(location: &Location) -> Result<(), Refusal> {
    match location.meta.kind {
        Kind::File | Kind::Symlink => Ok(()),
        Kind::Dir | Kind::Other => Err(Refusal::UnknownKind {
            path: location.path.clone(),
        }),
    }
}
