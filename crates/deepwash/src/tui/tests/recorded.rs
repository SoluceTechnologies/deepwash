use std::path::Path;
use std::{env, fs};

use super::person::Person;

const RECORD: &str = "DEEPWASH_TEST_RECORD_SCREENS";

pub fn compare(person: &mut Person, name: &str, (width, height): (u16, u16)) {
    person.resize(width, height);
    let screen = hide_version(&person.look());
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tui/tests/screens");
    let file = folder.join(format!("{name}_{width}x{height}.txt"));
    if env::var_os(RECORD).is_some() {
        fs::write(&file, &screen).unwrap();
    }
    let expected = fs::read_to_string(&file).unwrap_or_default();
    let expected = expected.replace("\r\n", "\n");
    assert_eq!(
        screen,
        expected,
        "\n{screen}\nis not what {} holds. If it is right, run the test once with {RECORD}=1",
        file.display()
    );
}

fn hide_version(screen: &str) -> String {
    let Some((first, rest)) = screen.split_once('\n') else {
        return screen.into();
    };
    let edge = first.find(['│', '|']);
    let Some(edge) = edge.filter(|edge| first[..*edge].contains("deepwash")) else {
        return screen.into();
    };
    let (name, title) = first.split_at(edge);
    let width = name.chars().count();
    let name = name.split("deepwash").next().unwrap_or_default();
    let name = format!("{name}deepwash VERSION");
    format!("{name:<width$}{title}\n{rest}")
}
