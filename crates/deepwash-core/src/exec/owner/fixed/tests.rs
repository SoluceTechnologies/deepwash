use super::table::TABLE;

const SHELLS_AND_WRITERS: [&str; 9] = [
    "sh",
    "bash",
    "zsh",
    "env",
    "tee",
    "dd",
    "osascript",
    "perl",
    "python3",
];

#[test]
fn every_fixed_command_names_one_program_and_its_source() {
    for fixed in TABLE {
        assert!(!fixed.program.contains(['/', ' ']), "{fixed:?}");
        assert!(!SHELLS_AND_WRITERS.contains(&fixed.program), "{fixed:?}");
        assert!(fixed.source.starts_with("https://"), "{fixed:?}");
        assert!(!fixed.arguments.is_empty(), "{fixed:?}");
    }
}

#[test]
fn the_administrator_runs_one_command_that_names_one_package() {
    let mut commands = TABLE.iter().filter(|fixed| fixed.needs_administrator);
    let only = commands.next().unwrap();
    assert_eq!(
        (only.program, only.arguments),
        ("dpkg", &["--remove", "deepwash"][..])
    );
    assert!(commands.next().is_none());
}
