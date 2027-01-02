use std::path::Path;

use super::listing::Problem;
use super::survey::Survey;
use crate::platform::Kind;

impl Survey<'_> {
    pub fn find_missing_proof<'a>(
        &self,
        folder: &Path,
        proof: &'a [String],
    ) -> Result<Option<&'a str>, Problem> {
        let folder = self.resolve(folder)?;
        for name in proof {
            match self.describe(&folder.join(name)).map(|found| found.kind) {
                Ok(Kind::File | Kind::Dir) => {}
                Ok(Kind::Symlink | Kind::Other) | Err(Problem::Missing) => return Ok(Some(name)),
                Err(problem) => return Err(problem),
            }
        }
        Ok(None)
    }
}
