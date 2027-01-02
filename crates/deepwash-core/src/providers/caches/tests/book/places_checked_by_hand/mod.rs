mod packages;
mod tools;

pub fn list_places_checked_by_hand() -> Vec<(&'static str, &'static str)> {
    [packages::PLACES_OF_PACKAGES, tools::PLACES_OF_TOOLS].concat()
}
