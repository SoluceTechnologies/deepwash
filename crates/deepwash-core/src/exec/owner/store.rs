use windows::Management::Deployment::PackageManager;
use windows::core::HSTRING;

use super::{OwnerError, OwnerTools};
use crate::model::{Size, Target};
use crate::platform::{StorePackage, read_store_packages};
use crate::sanitize::clean_text;

const NAME: &str = "Windows";
const WAY_BACK: &str = "The Microsoft Store, or its maker, can install it again";

pub(super) fn remove_store_package(
    tools: &OwnerTools,
    target: &Target,
) -> Result<Size, OwnerError> {
    let Some(package) = target.list_packages_that_go().first() else {
        return Err(OwnerError::WrongTarget("another item".into()));
    };
    if tools.is_closed || !tools.asks_the_system {
        return Err(OwnerError::Changed);
    }
    let before = list_packages().map_err(OwnerError::NotAskedAgain)?;
    if !before.iter().any(|one| one.full_name == *package) {
        return Err(OwnerError::Changed);
    }
    let answer = remove(package);
    let after = list_packages().map_err(|cause| OwnerError::NotCompared {
        program: NAME,
        cause,
    })?;
    let is_there = |name: &str| after.iter().any(|one| one.full_name == name);
    let is_still_there = is_there(package);
    let gone = before.iter().filter(|one| one.is_an_application);
    let gone = gone.filter(|one| one.full_name != *package && !is_there(&one.full_name));
    let names: Vec<String> = gone.map(|one| clean_text(one.full_name.as_ref())).collect();
    let failure = answer.err().filter(|_| is_still_there);
    if !names.is_empty() {
        let failure = failure.map(|cause| format!(", and it kept this one: {cause}"));
        return Err(OwnerError::RemovedMore {
            program: NAME,
            names,
            failure: failure.unwrap_or_default(),
            way_back: WAY_BACK.into(),
        });
    }
    match failure {
        Some(cause) => Err(OwnerError::Lost {
            program: NAME.into(),
            cause,
        }),
        None if is_still_there => Err(OwnerError::Lost {
            program: NAME.into(),
            cause: "it says that the application is gone, and still lists it".into(),
        }),
        None => Ok(Size::Unknown),
    }
}

fn list_packages() -> Result<Vec<StorePackage>, String> {
    read_store_packages().map_err(|error| error.to_string())
}

#[allow(
    clippy::disallowed_methods,
    reason = "removes the package that the gate has cleared, for this account only"
)]
fn remove(package: &str) -> Result<(), String> {
    let explain = |error: windows::core::Error| clean_text(error.message().as_ref());
    let removal = PackageManager::new().and_then(|windows| {
        let removal = windows.RemovePackageAsync(&HSTRING::from(package))?;
        removal.join()
    });
    let answer = removal.map_err(explain)?;
    if answer.ExtendedErrorCode().map_err(explain)?.is_ok() {
        return Ok(());
    }
    let text = answer.ErrorText().map_err(explain)?;
    Err(clean_text(text.to_string_lossy().as_ref()))
}
