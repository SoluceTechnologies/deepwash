use super::overlap::locate_item;
use super::path_items::goes_to_the_trash;
use super::unticked::SortedItems;
use crate::exec::Trash;
use crate::exec::trash::is_at_or_below;
use crate::model::Item;
use crate::platform::Mounts;

const WHY: &str = "something goes to the Trash in this run, and this would remove it for good. \
    Empty the Trash in a run of its own";

pub fn refuse_to_empty_a_trash_that_fills<'plan>(
    items: Vec<&'plan Item>,
    trash: &Trash,
    mounts: &Mounts,
) -> SortedItems<'plan> {
    let is_filling = items.iter().any(|item| goes_to_the_trash(item));
    let place = trash.find_place().filter(|_| is_filling);
    let empties_it = |item: &&Item| {
        if item.find_path().is_none() {
            return false;
        }
        let found = locate_item(item, mounts);
        !goes_to_the_trash(item)
            && place
                .is_some_and(|place| is_at_or_below(&found, place) || is_at_or_below(place, &found))
    };
    let (refused, accepted): (Vec<&Item>, Vec<&Item>) = items.into_iter().partition(empties_it);
    let refused = refused.into_iter();
    SortedItems {
        accepted,
        refused: refused.map(|item| (item.id.as_str(), WHY.into())).collect(),
    }
}
