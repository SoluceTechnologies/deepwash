mod ai;
mod packages;
mod tools;

pub fn list_places_checked_by_hand() -> Vec<(&'static str, &'static str)> {
    [
        ai::PLACES_OF_AI,
        packages::PLACES_OF_PACKAGES,
        tools::PLACES_OF_TOOLS,
    ]
    .concat()
}
