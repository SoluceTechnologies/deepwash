use crate::upkeep::answer::{Answer, Search, count_things};
use crate::upkeep::checks::folders::{has_ending, walk};
use crate::upkeep::computer::Computer;

const FOLDER: &str = "etc";
const ENDINGS_OF_NEW_VERSIONS: [&str; 4] = [".dpkg-dist", ".ucf-dist", ".rpmnew", ".pacnew"];

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    let mut search = Search::default();
    let folder = computer.root.join(FOLDER);
    walk(
        computer,
        &folder,
        &mut search,
        &mut |path, found, search| {
            if found.is_file() && has_ending(path, &ENDINGS_OF_NEW_VERSIONS) {
                search.found.push(path.to_string_lossy().into_owned());
            }
        },
    );
    let describe = |count| {
        let files = count_things(count, "new settings file waits", "new settings files wait");
        format!("{files} beside the one in use")
    };
    search.judge(describe, "No new settings file waits below /etc")
}
