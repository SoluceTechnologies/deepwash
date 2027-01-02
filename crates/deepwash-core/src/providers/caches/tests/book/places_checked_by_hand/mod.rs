mod ai;
mod applications;
mod packages;
mod tools;

pub fn list_places_checked_by_hand() -> Vec<(&'static str, &'static str)> {
    [
        ai::PLACES_OF_AI,
        applications::PLACES_OF_APPLICATIONS,
        packages::PLACES_OF_PACKAGES,
        tools::PLACES_OF_TOOLS,
    ]
    .concat()
}
